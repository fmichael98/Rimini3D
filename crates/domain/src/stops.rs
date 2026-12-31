//! What stops and what carries somebody on foot, thing by thing: every
//! building, wall, monument and lamp of a city as the obstacles and the
//! floors ([`crate::floor`]) that are **where it is drawn**, no nearer and
//! no further.
//!
//! The city puts them in its grids and answers from them
//! ([`City::push_out`](crate::city::City::push_out),
//! [`City::support`](crate::city::City::support)); `rimini-worldgen` lays
//! them on the triangles it draws and says where the two part (its module
//! `audit`). Whoever teaches the world to draw something new says here what
//! of it stops.

use glam::Vec2;

use crate::barrier::{BarrierMake, Masonry};
use crate::bollard::BollardShape;
use crate::bridge::BridgeSurvey;
use crate::canopy::Make;
use crate::castle::Castle;
use crate::city::{
    ArchBridge, AreaKind, Barrier, BarrierKind, BridgeEdge, BridgeSide, Building, BuildingKind,
    CityParts, HEADROOM, Monument, PORTICO, Prop, PropKind, Street, crossings,
};
use crate::clock_tower::ClockTower;
use crate::floor::{self, Floor, Obstacle, Reach, Solid, Under, ring};
use crate::fountain::Fountain;
use crate::math::{TAU, right_of, sin_cos};
use crate::matter::Matter;
use crate::old_wall::OldWall;
use crate::planter::PotShape;
use crate::quay::Fall;
use crate::railway::Platform;
use crate::rng::DetRng;
use crate::shape::Polygon;
use crate::statue::Statue;
use crate::temple::Temple;
use crate::terrain::Terrain;
use crate::walk::STEP_RISE;

/// Half of what is left of a hedge where its branches stop, at least, in
/// metres.
const CORE: f32 = 0.06;
/// A parapet of a road bridge: how high and how thick, in metres.
pub const PARAPET: (f32, f32) = (1.0, 0.25);
/// A railing at the side of a bridge: how high and how thick, in metres.
pub const RAILING: (f32, f32) = (1.05, 0.06);
/// The parapets of an old bridge nobody measured: how thick, how high.
pub const STONE_PARAPET: (f32, f32) = (0.45, 1.0);
/// A post of a canopy: how thick it is, and how far in from the corner of
/// the roof it stands.
pub const POST: (f32, f32) = (0.14, 0.3);
/// A pier of a portico: how wide its shaft is.
pub const PIER: f32 = 0.55;
/// The basin of a fountain nobody measured: its radius at the ground, the
/// inner one, how high its rim is.
pub const BASIN: (f32, f32, f32) = (2.55, 2.2, 0.62);
/// What stands in that basin: how thick the stem is, how wide the bowl on
/// it, from where to where the bowl is.
pub const STEM: (f32, f32, (f32, f32)) = (0.42, 1.05, (1.5, 2.85));
/// A bench: how long, how deep, how high its back is.
pub const BENCH: (f32, f32, f32) = (1.7, 0.5, 0.93);
/// A bench of stone in one piece: how long, how deep, how high.
pub const STONE_BENCH: (f32, f32, f32) = (1.9, 0.5, 0.46);
/// A barrier thicker than this stops at its faces; a thinner one at its
/// line, which the body, wider than half of it, never reaches.
const THIN: f32 = 0.4;
/// How long the pieces of something that is not as high from end to end, or
/// that follows the ground without being ground, are, in metres.
const PIECE: f32 = 1.0;
/// The side of a piece of a platform this near its outline is its edge.
const EDGE: f32 = 0.05;
/// Shorter than this is nothing, in metres.
const NOTHING: f32 = 0.05;

/// What stops and what carries.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Stops {
    /// What one does not walk through.
    pub(crate) obstacles: Vec<Obstacle>,
    /// What one stands on besides the ground. Heights above the sea.
    pub(crate) floors: Vec<Floor>,
    /// Where one stands on the ground inside a building.
    pub(crate) grounds: Vec<Polygon>,
    /// What stands on its own with a plan: in the middle of it nobody stands.
    pub(crate) solids: Vec<Solid>,
    /// The outer edges of the parapets of road bridges, each with the
    /// outside on its right.
    pub(crate) parapets: Vec<BridgeEdge>,
    /// The walls behind the quays.
    pub(crate) falls: Vec<Fall>,
    /// The water of the fountains: nobody is put down there.
    pub(crate) basins: Vec<Polygon>,
}

/// Everything that stops and everything that carries in a city.
pub(crate) fn of(parts: &CityParts) -> Stops {
    let mut stops = Stops::default();
    for building in &parts.buildings {
        stops.building(building, &parts.terrain);
    }
    for walkway in &parts.walkways {
        // On the ground where it stands.
        let level = parts.terrain.height_at(walkway.at());
        for floor in walkway.floors() {
            stops.floor(floor.clone().lifted(level));
        }
        for pair in walkway
            .rails()
            .iter()
            .flat_map(|rail| rail.posts.windows(2))
        {
            let ((a, low), (b, high)) = (pair[0], pair[1]);
            let reach = Reach::between(low.min(high), low.max(high) + RAILING.0);
            let rail = Obstacle::wall(a, b, 0.0, Matter::Iron);
            let rail = reach.map(|reach| rail.reaching(reach).standing_at(level));
            stops.obstacles.extend(rail);
        }
    }
    for platform in &parts.platforms {
        stops.platform(platform, &parts.terrain);
    }
    for barrier in &parts.barriers {
        stops.barrier(barrier);
    }
    // Shrubs are leaves: one wades through the low ones and sinks a little
    // into the others (and into a hedge).
    for shrubs in &parts.shrubs {
        if let Some(deep) = shrubs.sinks() {
            let plan = drawn_in(shrubs.outline(), deep);
            stops.on_the_ground(plan, shrubs.height(), Matter::Foliage);
        }
    }
    stops.banks(parts);
    stops.quays(parts);
    for street in parts.streets.iter().filter(|street| street.is_bridge()) {
        if !on_a_monument(&parts.monuments, street) {
            stops.road_bridge(parts, street);
        }
    }
    for monument in &parts.monuments {
        stops.monument(monument, &parts.terrain);
    }
    for prop in &parts.props {
        stops.prop(prop, parts.terrain.height_at(prop.at));
    }
    stops
}

/// Whether a street is carried by a monument that builds its own bridge.
pub fn on_a_monument(monuments: &[Monument], street: &Street) -> bool {
    monuments.iter().any(|monument| {
        let Monument::Bridge(bridge) = monument else {
            return false;
        };
        let (from, to) = (bridge.from(), bridge.to());
        let span = to - from;
        let reach = bridge.width() * 0.5 + 1.0;
        street.line().points().iter().all(|point| {
            let along = ((*point - from).dot(span) / span.length_squared()).clamp(0.0, 1.0);
            point.distance(from + span * along) <= reach
        })
    })
}

/// The way a bench lies: if nobody says, its id does.
pub fn bench_along(prop: &Prop) -> Vec2 {
    if let PropKind::StoneBench(bearing) = prop.kind {
        let (east, north) = sin_cos(f32::from(bearing).to_radians());
        return Vec2::new(east, north);
    }
    let turn = DetRng::new(prop.id.0 ^ 0x50_52_4F_50).range(0.0, TAU);
    let (sin, cos) = sin_cos(turn);
    // On the plan north is up; in the world it is backwards.
    Vec2::new(cos, -sin)
}

/// A regular plan around a point.
fn round(at: Vec2, radius: f32, sides: u8) -> Vec<Vec2> {
    (0..sides)
        .map(|side| {
            let (sin, cos) = sin_cos(TAU * f32::from(side) / f32::from(sides));
            at + Vec2::new(cos, sin) * radius
        })
        .collect()
}

/// A rectangle around a point, `along` as long as `half.0` each way.
fn block(at: Vec2, along: Vec2, half: (f32, f32)) -> Vec<Vec2> {
    let across = Vec2::new(-along.y, along.x) * half.1;
    let along = along * half.0;
    vec![
        at - along - across,
        at + along - across,
        at + along + across,
        at - along + across,
    ]
}

impl Stops {
    fn floor(&mut self, floor: Floor) {
        floor.sides(&mut self.obstacles);
        self.floors.push(floor);
    }

    /// Something solid with this plan that fills these heights above
    /// `level`: one stands around it.
    fn solid(
        &mut self,
        plan: impl IntoIterator<Item = Vec2>,
        reach: Option<Reach>,
        level: f32,
        matter: Matter,
    ) {
        if let (Ok(plan), Some(reach)) = (Polygon::plan(plan), reach) {
            self.stand(Solid::new(plan, reach, matter).standing_at(level));
        }
    }

    /// Something with a plan that follows the ground.
    fn on_the_ground(&mut self, plan: impl IntoIterator<Item = Vec2>, top: f32, matter: Matter) {
        if let Ok(plan) = Polygon::plan(plan) {
            self.stand(Solid::new(plan, Reach::from_the_ground(top), matter));
        }
    }

    fn stand(&mut self, solid: Solid) {
        self.obstacles.extend(solid.sides());
        self.solids.push(solid);
    }

    fn around(&mut self, plan: &Polygon, outward: bool, reach: Reach, level: f32, matter: Matter) {
        let mut sides = Vec::new();
        ring(plan, outward, reach.top(), matter, &mut sides);
        let sides = sides.into_iter();
        self.obstacles
            .extend(sides.map(|side| side.reaching(reach).standing_at(level)));
    }

    /// The walls of a building: its outline and its courtyards, open where
    /// it lets people in, with what stands and what carries inside.
    fn building(&mut self, building: &Building, terrain: &Terrain) {
        // Built level, at the height the building stands at. Its walls end at
        // its eaves: whoever is on a roof walks on it, down to its edge and
        // over it.
        let level = crate::standing::level(terrain, building);
        let (base, top) = (building.base(), building.eaves());
        let matter = building.finish().matter();
        if building.kind() == BuildingKind::Canopy {
            self.canopy(building, level);
            return;
        }
        // What hangs over a passage begins above the heads.
        let reach = if base > 0.0 {
            Reach::between(base, top)
        } else {
            Some(Reach::from_the_ground(top))
        };
        let Some(reach) = reach else { return };
        let access = (base <= HEADROOM)
            .then(|| floor::access_of(building, top, terrain))
            .flatten();
        match access {
            None => self.around(building.outline(), true, reach, level, matter),
            Some((access, _)) => {
                for side in building.outline().edges() {
                    let walls = access.wall(side, top, matter).into_iter();
                    self.obstacles
                        .extend(walls.map(|wall| wall.standing_at(level)));
                }
                let walls = access.walls.iter();
                self.obstacles
                    .extend(walls.map(|wall| wall.standing_at(level)));
                for solid in access.solids {
                    self.stand(solid.standing_at(level));
                }
                for floor in access.floors {
                    self.floor(floor.lifted(level));
                }
                self.grounds.extend(access.grounds);
            }
        }
        for yard in building.courtyards() {
            self.around(yard, false, reach, level, matter);
        }
    }

    /// A roof on posts: one walks under it, around the posts (or around the
    /// piers in a row down its middle).
    fn canopy(&mut self, building: &Building, level: f32) {
        let eaves = building.eaves();
        let whole = Reach::between(building.base(), eaves).map(grounded);
        let (thick, matter) = if let Some(canopy) = building.canopy() {
            let matter = match canopy.make() {
                Make::Stone => Matter::Stone,
                Make::Steel => Matter::Iron,
            };
            if let Some((long, thick)) = canopy.pier() {
                for foot in canopy.feet() {
                    let pier = block(*foot, canopy.along(), (long * 0.5, thick * 0.5));
                    self.solid(pier, whole, level, matter);
                }
            }
            (canopy.slab(), matter)
        } else {
            for foot in posts(building) {
                let post = block(foot, Vec2::X, (POST.0 * 0.5, POST.0 * 0.5));
                self.solid(post, whole, level, Matter::Iron);
            }
            (0.5, Matter::Iron)
        };
        if let Some(roof) = Reach::between(eaves, eaves + thick) {
            self.around(building.outline(), true, roof, level, matter);
        }
    }

    /// The pavement of a platform, piece by piece, each a floor at its own
    /// level: one steps up onto it where it is low, or jumps where it
    /// stands over the tracks. Between two pieces there is no side.
    fn platform(&mut self, platform: &Platform, terrain: &Terrain) {
        for slice in platform.slices(terrain) {
            let corners = slice.corners();
            let floor = Floor::new(corners, slice.level(), Under::Solid, Matter::Paving);
            let Ok(floor) = floor else { continue };
            let mut sides = Vec::new();
            floor.sides(&mut sides);
            sides.retain(|side| {
                let middle = side.a.midpoint(side.b);
                platform.outline().distance_to_edge(middle) < EDGE
            });
            self.obstacles.append(&mut sides);
            self.floors.push(floor);
        }
    }

    /// What of a wall or a fence one cannot walk through: a thin one
    /// is its line; a thick one is as wide as it is drawn, stretch by
    /// stretch, and stops at its faces. All of them follow the ground.
    /// A low hedge is none of these, and a high one stops a little inside
    /// its leaves.
    fn barrier(&mut self, barrier: &Barrier) {
        let deep = if barrier.kind() == BarrierKind::Hedge {
            match crate::shrubs::sinks(barrier.height()) {
                None => return,
                Some(deep) => deep,
            }
        } else {
            0.0
        };
        let matter = barrier_matter(barrier);
        let (start, end) = (
            barrier.height(),
            barrier.make().and_then(BarrierMake::end_height),
        );
        let half = barrier.thickness() * 0.5;
        let half = (half - deep).max(half.min(CORE));
        // As they usually are, each stretch is drawn half its thickness
        // longer at both ends; a wall somebody saw ends where it ends.
        let beyond = if barrier.make().is_some() { 0.0 } else { half };
        let whole = barrier.line().length().max(NOTHING);
        let mut walked = 0.0;
        for (a, b) in barrier.line().segments() {
            let length = a.distance(b);
            // One that comes down does it piece by piece.
            let pieces = match end {
                Some(end) if (end - start).abs() > 0.02 => (length / PIECE).ceil().max(1.0),
                _ => 1.0,
            };
            let along = (b - a).normalize_or(Vec2::X);
            let mut piece = 0.0;
            while piece < pieces {
                let (from, to) = (piece / pieces, (piece + 1.0) / pieces);
                let share = (walked + length * f32::midpoint(from, to)) / whole;
                let top = end.map_or(start, |end| start + (end - start) * share);
                let (from, to) = (a.lerp(b, from), a.lerp(b, to));
                if barrier.thickness() <= THIN {
                    self.obstacles.push(Obstacle::wall(from, to, top, matter));
                } else {
                    let middle = from.midpoint(to);
                    let plan = block(middle, along, (from.distance(to) * 0.5 + beyond, half));
                    self.on_the_ground(plan, top, matter);
                }
                piece += 1.0;
            }
            walked += length;
        }
    }

    /// The edges of the water: it is the water that stops, not a wall. Where
    /// a bridge lands, the bank is open.
    fn banks(&mut self, parts: &CityParts) {
        let strips: Vec<_> = crossings(parts).collect();
        for area in parts
            .areas
            .iter()
            .filter(|area| area.kind() == AreaKind::Water)
        {
            let holes = area.holes().iter().map(|hole| (hole, false));
            for (shore, outward) in std::iter::once((area.outline(), true)).chain(holes) {
                let mut banks = Vec::new();
                ring(shore, outward, 0.0, Matter::Water, &mut banks);
                for bank in banks {
                    let mut kept = vec![(0.0, 1.0)];
                    for strip in &strips {
                        kept = strip.cut(bank.a, bank.b, &kept);
                    }
                    for (low, high) in kept {
                        let (a, b) = (bank.a.lerp(bank.b, low), bank.a.lerp(bank.b, high));
                        if a.distance(b) > NOTHING {
                            self.obstacles
                                .push(Obstacle { a, b, ..bank }.reaching(Reach::SKY));
                        }
                    }
                }
            }
        }
    }

    /// The walls behind the quays: they stop whoever stands at their foot.
    /// From above nothing does: one falls, and what stops the fall is seen.
    fn quays(&mut self, parts: &CityParts) {
        let wet = |a: Vec2, b: Vec2| over_water(parts, a, b);
        for quay in parts.terrain.quays() {
            for fall in quay.falls(&parts.terrain, &wet) {
                let high = f32::midpoint(fall.high.0, fall.high.1);
                let low = f32::midpoint(fall.low.0, fall.low.1);
                if high - low > STEP_RISE {
                    let matter = masonry_matter(fall.wall.0);
                    self.obstacles.push(Obstacle {
                        two_sided: false,
                        ..Obstacle::wall(fall.from, fall.to, high, matter).standing_at(0.0)
                    });
                }
                self.falls.push(fall);
            }
        }
    }

    /// The parapets of a road bridge: along the sides of its roadway, where
    /// there is water beside it. Over dry land there is none, nor across
    /// another bridge that joins it: one walks from one to the other.
    fn road_bridge(&mut self, parts: &CityParts, street: &Street) {
        let (line, width) = street.crossing();
        let ((height, thick), matter) = match street.side() {
            BridgeSide::Parapet => (PARAPET, Matter::Stone),
            BridgeSide::Railing => (RAILING, Matter::Iron),
        };
        let half = width * 0.5;
        let strips: Vec<_> = crossings(parts).collect();
        for side in [1.0, -1.0] {
            let edge = beside(&line, half * side);
            // Whether there is water is asked just outside the parapet.
            let outside = beside(&line, (half + 0.3) * side);
            for (pair, probe) in edge.windows(2).zip(outside.windows(2)) {
                let mut open = over_water(parts, probe[0], probe[1]);
                for strip in &strips {
                    open = strip.cut(probe[0], probe[1], &open);
                }
                for (start, end) in open {
                    let (from, to) = (pair[0].lerp(pair[1], start), pair[0].lerp(pair[1], end));
                    if from.distance(to) < NOTHING {
                        continue;
                    }
                    // The outside on the right of who walks along it.
                    let (from, to) = if side > 0.0 { (from, to) } else { (to, from) };
                    let inwards = -right_of((to - from).normalize_or(Vec2::X)) * thick;
                    let plan = [from, to, to + inwards, from + inwards];
                    if let Ok(plan) = Polygon::plan(plan) {
                        let reach = Reach::from_the_ground(height);
                        let solid = Solid::new(plan, reach, matter);
                        // Beyond its outer face there is only water: nobody
                        // stands there, nobody is pushed there.
                        let outwards = -inwards.normalize_or_zero();
                        let sides = solid.sides();
                        self.obstacles
                            .extend(sides.filter(|side| side.normal.dot(outwards) < 0.99));
                        self.solids.push(solid);
                    }
                    let side = street.side();
                    self.parapets.push(BridgeEdge { from, to, side });
                }
            }
        }
    }

    /// What of a monument one cannot walk through.
    fn monument(&mut self, monument: &Monument, terrain: &Terrain) {
        match monument {
            Monument::Arch(arch) => {
                let level = terrain.height_at(arch.centre());
                for (plan, reach) in arch.standing() {
                    self.solid(plan, reach, level, Matter::Stone);
                }
                let treads = arch.blocks().map(|blocks| blocks.treads(arch));
                for (plan, middle, height) in treads.into_iter().flatten() {
                    let tread = Floor::new(plan, height, Under::Solid, Matter::Stone);
                    if let Ok(tread) = tread {
                        self.floor(tread.lifted(terrain.height_at(middle)));
                    }
                }
                // The vault, over the heads of who walks through.
                let half = arch.opening_width() * 0.5;
                let over = Reach::between(arch.opening_height() - half, arch.height());
                let over = over.map(|over| {
                    let (a, b) = (
                        arch.centre() - arch.across() * half,
                        arch.centre() + arch.across() * half,
                    );
                    let wall = Obstacle::wall(a, b, arch.height(), Matter::Stone);
                    wall.reaching(over).standing_at(level)
                });
                self.obstacles.extend(over);
                for (stump, height) in arch.stumps() {
                    let reach = Reach::from_the_ground(height);
                    self.solid(stump.points().to_vec(), Some(reach), level, Matter::Stone);
                }
            }
            Monument::Temple(temple) => self.temple(temple, terrain.height_at(temple.centre())),
            Monument::ClockTower(tower) => {
                self.clock_tower(tower, terrain.height_at(tower.centre()));
            }
            Monument::Fountain(fountain) => {
                self.fountain(fountain, terrain.height_at(fountain.centre()));
            }
            Monument::Statue(statue) => self.statue(statue, terrain.height_at(statue.centre())),
            Monument::Bridge(bridge) => self.stone_bridge(bridge, terrain),
            Monument::OldWall(wall) => self.old_wall(wall, terrain),
            Monument::Castle(castle) => self.castle(castle, terrain),
        }
    }

    /// One walks under the arch of an old wall and around its bodies. Its
    /// heights are above the sea; without a survey of the ground it stands on
    /// the ground there is.
    fn old_wall(&mut self, wall: &OldWall, terrain: &Terrain) {
        let level = wall.level_over(terrain);
        for (plan, reach, matter) in wall.stops() {
            self.solid(plan, Some(reach), level, matter);
        }
    }

    /// One walks through the gates of a castle and around its works, whose
    /// scarps stop at the height they are met. Its heights are above the sea
    /// already; without a survey of the ground its gate is at the bottom.
    fn castle(&mut self, castle: &Castle, terrain: &Terrain) {
        let level = if terrain.is_flat() {
            terrain.height_at(castle.centre()) - castle.ground()
        } else {
            0.0
        };
        for (plan, reach) in castle.standing() {
            self.solid(plan, reach, level, Matter::Brick);
        }
    }

    /// The steps around a temple are climbed; its door is shut: one walks
    /// around its walls and the columns at their corners.
    fn temple(&mut self, temple: &Temple, level: f32) {
        for (plan, height) in temple.steps() {
            let step = Floor::new(plan, height, Under::Solid, Matter::Stone);
            if let Ok(step) = step {
                self.floor(step.lifted(level));
            }
        }
        let top = Some(Reach::from_the_ground(temple.walls()));
        self.solid(temple.ring(temple.wall()), top, level, Matter::Plaster);
        let (out, radius) = temple.column();
        for corner in temple.ring(out) {
            self.solid(round(corner, radius, 8), top, level, Matter::Plaster);
        }
    }

    /// One walks under the arches of the loggia at the foot of a tower,
    /// around its piers; without a loggia, around the tower.
    fn clock_tower(&mut self, tower: &ClockTower, level: f32) {
        let [base, _, _, top] = tower.levels();
        let stem = if base > 0.0 {
            Reach::between(base, top)
        } else {
            Some(Reach::from_the_ground(top))
        };
        if let Some(stem) = stem {
            self.solid(
                tower.outline().points().to_vec(),
                Some(stem),
                level,
                Matter::Brick,
            );
        }
        if base <= 0.0 {
            return;
        }
        for pier in tower.piers() {
            let whole = Reach::from_the_ground(base);
            self.solid(pier.points().to_vec(), Some(whole), level, Matter::Stone);
        }
        if let Some(over) = tower
            .springing()
            .and_then(|from| Reach::between(from, base))
        {
            self.solid(
                tower.lintel().points().to_vec(),
                Some(over),
                level,
                Matter::Stone,
            );
        }
    }

    /// One leans on the rim of each basin, and gets over it only with a
    /// jump; what stands in the water stops as high as it is; one passes
    /// between the bollards around it.
    fn fountain(&mut self, fountain: &Fountain, level: f32) {
        let basins = fountain
            .basins()
            .iter()
            .map(|basin| (fountain.plan(), basin.radius, basin.rim));
        let drums = fountain
            .drums()
            .iter()
            .map(|drum| (drum.plan, drum.radius, drum.top));
        for (plan, radius, top) in basins.chain(drums) {
            let ring = fountain.ring(plan, radius);
            let reach = Some(Reach::from_the_ground(top));
            self.solid(ring, reach, level, Matter::Marble);
        }
        self.basins.push(fountain.outline().clone());
        if let Some(bollards) = fountain.bollards() {
            let reach = Some(Reach::from_the_ground(bollards.height));
            for at in fountain.bollard_points() {
                self.solid(round(at, bollards.radius, 8), reach, level, Matter::Stone);
            }
        }
    }

    /// The plinth is a low wall of stone around the foot; the shaft stands
    /// on it; the cornice and the figure on it are wider again, above the heads.
    fn statue(&mut self, statue: &Statue, level: f32) {
        let ((_, plinth), (wide, deep)) = (statue.plinth(), statue.cornice());
        let low = Reach::from_the_ground(plinth);
        self.solid(
            statue.outline().points().to_vec(),
            Some(low),
            level,
            Matter::Marble,
        );
        let shaft = Some(Reach::from_the_ground(statue.pedestal()));
        self.solid(statue.plan(statue.shaft()), shaft, level, Matter::Marble);
        let over = Reach::between(statue.pedestal() - deep, statue.height());
        self.solid(statue.plan(wide), over, level, Matter::Marble);
    }

    /// The parapets of an old bridge, which follow its roadway, and the
    /// walkways at their foot.
    fn stone_bridge(&mut self, bridge: &ArchBridge, terrain: &Terrain) {
        let (from, to) = (bridge.from(), bridge.to());
        let (length, half) = (from.distance(to), bridge.width() * 0.5);
        let along = (to - from).normalize_or(Vec2::X);
        let survey = bridge.survey();
        let (thick, height) = survey.map_or(STONE_PARAPET, |survey| {
            (survey.parapet().thickness, survey.parapet().height)
        });
        // Where the inscription is, its slabs are higher.
        let mut runs = vec![(0.0, length, height)];
        if let Some(raised) = survey.and_then(BridgeSurvey::raised) {
            runs = vec![
                (0.0, raised.from, height),
                (raised.from, raised.to, raised.height),
                (raised.to, length, height),
            ];
        }
        for side in [right_of(along), -right_of(along)] {
            for &(start, end, top) in runs.iter().filter(|run| run.1 - run.0 > NOTHING) {
                let middle = from + along * f32::midpoint(start, end);
                let plan = block(
                    middle + side * (half + thick * 0.5),
                    along,
                    ((end - start) * 0.5, thick * 0.5),
                );
                self.on_the_ground(plan, top, Matter::Stone);
            }
            let Some(walk) = survey.and_then(BridgeSurvey::sidewalk) else {
                continue;
            };
            // Short level pieces, each at the height of the roadway there.
            let pieces = (length / PIECE).ceil().max(1.0);
            let mut piece = 0.0;
            while piece < pieces {
                let middle = from + along * (length * (piece + 0.5) / pieces);
                let plan = block(
                    middle + side * (half - walk.width * 0.5),
                    along,
                    (length / pieces * 0.5, walk.width * 0.5),
                );
                let top = terrain.height_at(middle + side * (half - walk.width * 0.5));
                let floor = Floor::new(plan, top + walk.height, Under::Solid, Matter::Stone);
                if let Ok(floor) = floor {
                    self.floor(floor);
                }
                piece += 1.0;
            }
        }
    }

    /// What of a small thing one runs into: trunk, post, pier, basin, bench.
    fn prop(&mut self, prop: &Prop, level: f32) {
        let (at, up) = (prop.at, |top: f32| Some(Reach::from_the_ground(top)));
        let radius = prop.kind.footprint();
        match prop.kind {
            PropKind::Tree(tree) => {
                let sides = if radius > 0.3 { 8 } else { 6 };
                let trunk = up((tree.height() * 0.5).max(2.5));
                self.solid(round(at, radius, sides), trunk, level, Matter::Wood);
            }
            PropKind::Lamp => {
                self.solid(round(at, radius, 6), up(4.6), level, Matter::Iron);
            }
            PropKind::TwinLamp(high, _)
            | PropKind::Lantern(high)
            | PropKind::CarriageLamp(high) => {
                let high = up(f32::from(high) / 10.0);
                self.solid(round(at, radius, 8), high, level, Matter::Iron);
            }
            PropKind::Mast(mast) => {
                self.solid(round(at, radius, 6), up(mast.height()), level, Matter::Iron);
            }
            PropKind::Pole(high) | PropKind::LightTower(high) => {
                let high = up(f32::from(high) / 10.0);
                self.solid(round(at, radius, 6), high, level, Matter::Iron);
            }
            PropKind::Basket => {
                self.solid(round(at, radius, 6), up(0.95), level, Matter::Iron);
            }
            PropKind::Pillar(bearing) => {
                let (east, north) = sin_cos(f32::from(bearing).to_radians());
                let shaft = block(at, Vec2::new(east, north), (PIER * 0.5, PIER * 0.5));
                self.solid(shaft, up(PORTICO), level, Matter::Stone);
            }
            PropKind::Fountain => {
                let (stem, bowl, (from, to)) = STEM;
                self.solid(round(at, BASIN.0, 16), up(BASIN.2), level, Matter::Stone);
                self.solid(round(at, stem, 8), up(from), level, Matter::Stone);
                let over = Reach::between(from, to);
                self.solid(round(at, bowl, 12), over, level, Matter::Stone);
                self.basins.extend(Polygon::new(round(at, BASIN.0, 16)));
            }
            PropKind::Bollard(bollard) => {
                let sides = if radius > 0.1 { 8 } else { 6 };
                let top = up(bollard.foot() + bollard.height());
                let matter = match bollard.shape() {
                    BollardShape::Stone => Matter::Stone,
                    BollardShape::Pile | BollardShape::PileWithRing => Matter::Wood,
                    BollardShape::Post | BollardShape::Ball => Matter::Iron,
                };
                self.solid(round(at, radius, sides), top, level, matter);
            }
            PropKind::Planter(pot) => {
                let sides = match pot.shape() {
                    PotShape::Round => round(at, radius, 8),
                    PotShape::Box => block(at, Vec2::X, (radius, radius)),
                };
                self.solid(sides, up(pot.height()), level, Matter::Stone);
            }
            PropKind::Bench => {
                let (long, deep, high) = BENCH;
                let seat = block(at, bench_along(prop), (long * 0.5, deep * 0.5));
                self.solid(seat, up(high), level, Matter::Wood);
            }
            PropKind::StoneBench(_) => {
                let (long, deep, high) = STONE_BENCH;
                let seat = block(at, bench_along(prop), (long * 0.5, deep * 0.5));
                self.solid(seat, up(high), level, Matter::Stone);
            }
        }
    }
}

/// A line moved sideways to the right of who walks along it, its corners
/// kept corners.
fn beside(line: &[Vec2], by: f32) -> Vec<Vec2> {
    /// A corner is not moved further out than this many times as much.
    const SHARPEST: f32 = 2.5;
    let right = |a: Vec2, b: Vec2| right_of((b - a).normalize_or(Vec2::X));
    (0..line.len())
        .map(|index| {
            let before = index.checked_sub(1).map(|to| right(line[to], line[index]));
            let after = line.get(index + 1).map(|next| right(line[index], *next));
            let out = match (before, after) {
                (Some(before), Some(after)) => {
                    let middle = (before + after).normalize_or(before);
                    middle / middle.dot(before).max(1.0 / SHARPEST)
                }
                (Some(only), None) | (None, Some(only)) => only,
                (None, None) => Vec2::ZERO,
            };
            line[index] + out * by
        })
        .collect()
}

/// Where the posts of a canopy stand: a little in from the corners of its roof.
pub fn posts(building: &Building) -> impl Iterator<Item = Vec2> + '_ {
    let centre = building.outline().centroid();
    building
        .outline()
        .points()
        .iter()
        .map(move |corner| *corner + (centre - *corner).normalize_or_zero() * POST.1)
}

/// The same heights, but from the ground: what stands on it has no foot to
/// pass under.
fn grounded(reach: Reach) -> Reach {
    Reach::from_the_ground(reach.top())
}

/// The parts of the segment `a`–`b`, as shares of it, that are over water.
fn over_water(parts: &CityParts, a: Vec2, b: Vec2) -> Vec<(f32, f32)> {
    let waters = || {
        parts
            .areas
            .iter()
            .filter(|area| area.kind() == AreaKind::Water)
    };
    let mut cuts = vec![0.0, 1.0];
    let ahead = b - a;
    for area in waters() {
        for shore in std::iter::once(area.outline()).chain(area.holes()) {
            for (from, to) in shore.edges() {
                let side = to - from;
                let turn = ahead.perp_dot(side);
                if turn.abs() < 1e-9 {
                    continue;
                }
                let (here, there) = (
                    (from - a).perp_dot(side) / turn,
                    (from - a).perp_dot(ahead) / turn,
                );
                if (0.0..=1.0).contains(&here) && (0.0..=1.0).contains(&there) {
                    cuts.push(here);
                }
            }
        }
    }
    cuts.sort_by(f32::total_cmp);
    let mut over: Vec<(f32, f32)> = Vec::new();
    for pair in cuts.windows(2) {
        let middle = a.lerp(b, f32::midpoint(pair[0], pair[1]));
        if pair[1] - pair[0] < 1e-6 || !waters().any(|area| area.covers(middle)) {
            continue;
        }
        match over.last_mut() {
            Some(last) if last.1 >= pair[0] => last.1 = pair[1],
            _ => over.push((pair[0], pair[1])),
        }
    }
    over
}

/// An outline drawn in by so much all round; as it is where it is too narrow
/// for that.
fn drawn_in(outline: &Polygon, by: f32) -> Vec<Vec2> {
    let points = outline.points();
    let whole = || points.to_vec();
    let turn = |points: &[Vec2]| -> f32 {
        let next = points.iter().cycle().skip(1);
        points.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum()
    };
    let area = turn(points);
    let count = points.len();
    let inner: Vec<Vec2> = (0..count)
        .map(|at| {
            let (before, here) = (points[(at + count - 1) % count], points[at]);
            let after = points[(at + 1) % count];
            let inwards =
                |from: Vec2, to: Vec2| (to - from).perp().normalize_or_zero() * area.signum() * by;
            let (one, two) = (inwards(before, here), inwards(here, after));
            // Along the line between the two sides, not past a sharp corner.
            let both = one + two;
            let share = (2.0 * by * by / both.length_squared().max(1e-6)).min(2.0);
            here + both * share
        })
        .collect();
    let left = turn(&inner) / area;
    if (0.15..1.0).contains(&left) {
        inner
    } else {
        whole()
    }
}

/// What a wall, a fence, a hedge is made of.
fn barrier_matter(barrier: &Barrier) -> Matter {
    match (barrier.kind(), barrier.make().map(BarrierMake::masonry)) {
        (BarrierKind::Fence | BarrierKind::Chain, _) => Matter::Iron,
        (BarrierKind::Hedge, _) => Matter::Foliage,
        (BarrierKind::CityWall | BarrierKind::Wall, Some(masonry)) => masonry_matter(masonry),
        (BarrierKind::CityWall | BarrierKind::Wall, None) => Matter::Brick,
    }
}

/// What masonry is to whatever hits it.
fn masonry_matter(masonry: Masonry) -> Matter {
    match masonry {
        Masonry::Stone | Masonry::Concrete => Matter::Stone,
        Masonry::Marble => Matter::Marble,
        Masonry::Plaster => Matter::Plaster,
        Masonry::Sheet | Masonry::Corten => Matter::Iron,
        Masonry::Brick | Masonry::OldBrick => Matter::Brick,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::barrier::BarrierMakeSpec;
    use crate::canopy::CanopySpec;
    use crate::city::{Area, BuildingSpec, City, ElementId, Paving, StreetKind};
    use crate::fixtures::district_parts;
    use crate::walk::BODY_RADIUS;

    fn point(x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y)
    }

    fn rectangle(x: (f32, f32), y: (f32, f32)) -> Vec<Vec2> {
        vec![
            point(x.0, y.0),
            point(x.1, y.0),
            point(x.1, y.1),
            point(x.0, y.1),
        ]
    }

    #[test]
    fn low_leaves_are_walked_through_and_high_ones_give_way_a_little() {
        use crate::shrubs::SINKS;

        let bush = |height: f32| {
            crate::shrubs::Shrubs::new(crate::shrubs::ShrubsSpec {
                id: ElementId(8),
                outline: rectangle((10.0, 14.0), (-2.0, 2.0)),
                habit: crate::shrubs::ShrubHabit::Loose,
                height: Some(height),
                colour: None,
            })
        };
        let mut parts = empty();
        let line = vec![point(0.0, -5.0), point(0.0, 5.0)];
        let hedge =
            |height| Barrier::new(ElementId(7), BarrierKind::Hedge, line.clone(), Some(height));
        // Up to the waist: one wades through.
        parts.barriers = hedge(1.0).into_iter().collect();
        parts.shrubs = bush(0.9).into_iter().collect();
        assert_eq!((parts.barriers.len(), parts.shrubs.len()), (1, 1));
        let city = City::new(parts.clone()).expect("a place");
        for inside in [point(0.0, 0.0), point(12.0, 0.0)] {
            assert_eq!(city.push_out(inside, BODY_RADIUS, 0.0), inside);
        }
        // Higher: one sinks into the leaves, and there the branches stop.
        parts.barriers = hedge(1.9).into_iter().collect();
        parts.shrubs = bush(1.6).into_iter().collect();
        let city = City::new(parts.clone()).expect("a place");
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        let beside = city.push_out(point(0.2, 0.0), BODY_RADIUS, 0.0);
        assert!(near(beside.x, 0.35 - SINKS + BODY_RADIUS), "{beside}");
        let beside = city.push_out(point(10.0, 0.0), BODY_RADIUS, 0.0);
        assert!(near(beside.x, 10.0 + SINKS - BODY_RADIUS), "{beside}");
        // Who jumped on top of it stands there.
        assert_eq!(city.push_out(point(12.0, 0.0), BODY_RADIUS, 1.6).x, 12.0);
        // A wall on the same line is another thing.
        let wall = Barrier::new(ElementId(7), BarrierKind::Wall, line, None);
        parts.barriers = wall.into_iter().collect();
        let city = City::new(parts).expect("a place");
        assert_ne!(city.push_out(point(0.05, 0.0), BODY_RADIUS, 0.0).x, 0.05);
    }

    #[test]
    fn the_walls_of_a_house_end_at_its_eaves_and_leave_its_roof_free() {
        let city = City::new(district_parts()).expect("a town");
        let house = &city.buildings()[0];
        let (from, to) = house.outline().edges().next().expect("a wall");
        let out = (to - from).perp().normalize() * -0.1;
        let beside = from.midpoint(to) + out;
        let level = crate::standing::level(city.terrain(), house) - city.ground(beside);
        let moved = |feet: f32| city.push_out(beside, BODY_RADIUS, level + feet) != beside;
        assert!(moved(0.0) && moved(house.eaves() - 1.0));
        assert!(!moved(house.eaves()));
    }

    /// A flat place with nothing on it but a path far away.
    fn empty() -> CityParts {
        let path = vec![point(-60.0, -30.0), point(60.0, -30.0)];
        CityParts {
            buildings: Vec::new(),
            streets: Street::new(
                ElementId(1),
                path,
                StreetKind::Local,
                None,
                None,
                None,
                false,
            )
            .into_iter()
            .collect(),
            areas: Vec::new(),
            barriers: Vec::new(),
            shrubs: Vec::new(),
            props: Vec::new(),
            places: Vec::new(),
            monuments: Vec::new(),
            marks: Vec::new(),
            inlays: Vec::new(),
            beds: Vec::new(),
            walkways: Vec::new(),
            tracks: Vec::new(),
            platforms: Vec::new(),
            banks: Vec::new(),
            covers: Vec::new(),
            lights: Vec::new(),
            cables: Vec::new(),
            terrain: Terrain::flat(),
            ..district_parts()
        }
    }

    #[test]
    fn a_thick_wall_stops_at_its_faces_and_a_thin_one_at_its_line() {
        let line = || vec![point(100.0, 0.0), point(110.0, 0.0)];
        let wall =
            Barrier::new(ElementId(1), BarrierKind::Wall, line(), Some(1.2)).expect("a wall");
        let stops = |barrier: &Barrier| {
            let mut stops = Stops::default();
            stops.barrier(barrier);
            stops.obstacles
        };
        assert_eq!(stops(&wall).len(), 1);
        let make = |thickness, end_height| {
            BarrierMake::new(BarrierMakeSpec {
                thickness: Some(thickness),
                end_height,
                ..BarrierMakeSpec::default()
            })
            .expect("a make")
        };
        assert_eq!(stops(&wall.clone().made(make(0.3, None))).len(), 1);
        let parapet = stops(&wall.clone().made(make(0.8, None)));
        assert_eq!(parapet.len(), 4);
        for side in &parapet {
            // Each looks out of the wall, forty centimetres from its line
            // or at its ends.
            let out = side.a.midpoint(side.b) + side.normal * 0.1;
            assert!(!side.two_sided);
            assert!(
                out.y.abs() > 0.45 || !(100.0..=110.0).contains(&out.x),
                "{out}"
            );
            assert!((side.reach.top() - 1.2).abs() < 1e-6);
        }
        // One that goes up from 1.2 m to 2 is as high as it is, all along.
        let rising = stops(&wall.made(make(0.8, Some(2.0))));
        assert_eq!(rising.len(), 40);
        for side in &rising {
            let along = side.a.midpoint(side.b).x - 100.0;
            let there = 1.2 + 0.08 * along;
            assert!((side.reach.top() - there).abs() < 0.05, "{along} m along");
        }
    }

    #[test]
    fn who_walks_past_a_lamp_is_not_taken_through_it() {
        let mut parts = empty();
        parts.props = vec![Prop {
            id: ElementId(2),
            kind: PropKind::Lamp,
            at: Vec2::ZERO,
        }];
        let city = City::new(parts).expect("a place");
        for turn in 0..36_u8 {
            let (sin, cos) = sin_cos(TAU * f32::from(turn) / 36.0);
            for far in [0.40, 0.46, 0.55, 0.62, 0.7] {
                let at = point(cos, sin) * far;
                let there = city.push_out(at, BODY_RADIUS, 0.0);
                assert!(there.distance(at) < 0.06, "from {at} to {there}");
            }
            // Whoever comes into it goes back the way he came.
            let at = point(cos, sin) * 0.3;
            let there = city.push_out(at, BODY_RADIUS, 0.0);
            assert!(there.dot(at) > 0.0 && there.distance(at) < 0.25, "{there}");
        }
    }

    #[test]
    fn one_walks_under_a_roof_on_posts_around_its_posts() {
        let mut parts = empty();
        let outline = rectangle((0.0, 12.0), (0.0, 6.0));
        let mut roof = BuildingSpec::new(ElementId(3), outline, BuildingKind::Canopy);
        roof.height = Some(3.5);
        parts.buildings = vec![Building::new(roof).expect("a roof")];
        let city = City::new(parts).expect("a place");
        for free in [point(6.0, 3.0), point(6.0, 0.0), point(0.0, 3.0)] {
            assert!(city.is_free(free, BODY_RADIUS), "{free}");
        }
        for post in posts(&city.buildings()[0]) {
            assert!(!city.is_free(post, BODY_RADIUS), "{post}");
        }
        // Who jumps on a trampoline meets the roof.
        assert!(city.push_out(point(6.0, -0.1), BODY_RADIUS, 2.0).y < -0.3);
    }

    #[test]
    fn under_the_roof_of_a_platform_one_walks_around_the_piers() {
        let mut parts = empty();
        let outline = rectangle((0.0, 48.0), (0.0, 8.0));
        let mut roof = BuildingSpec::new(ElementId(3), outline, BuildingKind::Canopy);
        roof.eaves = Some(4.0);
        roof.canopy = Some(CanopySpec {
            pier: Some((1.0, 0.45)),
            pitch: 4.8,
            slab: 0.4,
            beam: None,
            aside: Vec2::ZERO,
            arm: None,
            fall: Vec2::ZERO,
            make: Make::Stone,
            colour: None,
        });
        parts.buildings = vec![Building::new(roof).expect("a roof")];
        let city = City::new(parts).expect("a place");
        let piers = city.buildings()[0].canopy().expect("piers").feet().to_vec();
        assert_eq!(piers.len(), 10);
        for pier in piers {
            assert!(!city.is_free(pier, BODY_RADIUS), "{pier}");
            // Along the row it is a metre long, across it half as much.
            assert!(!city.is_free(pier + point(0.7, 0.0), BODY_RADIUS));
            assert!(city.is_free(pier + point(0.0, 0.6), BODY_RADIUS));
        }
        // No posts at the corners.
        assert!(city.is_free(point(0.3, 0.3), BODY_RADIUS));
    }

    #[test]
    fn a_platform_is_a_kerb_too_high_to_step_on_and_a_ramp_at_its_end() {
        let mut parts = empty();
        // Level with the ground at its near end, 75 cm over it from ten metres on.
        let slab = Platform::new(ElementId(6), rectangle((0.0, 60.0), (0.0, 6.0)), None)
            .expect("a platform");
        let ends = [slab.edges_at(0.0), slab.edges_at(60.0)];
        let west = ends[0].expect("an end").0.x < 30.0;
        let ramp = if west {
            vec![(0.0, 0.05), (10.0, 0.75)]
        } else {
            vec![(50.0, 0.75), (60.0, 0.05)]
        };
        parts.platforms = vec![slab.surveyed(ramp).expect("heights")];
        let city = City::new(parts).expect("a place");
        // From the tracks beside it the feet stop at its edge; the body does
        // not: there is no wall over it.
        let there = city.push_out(point(30.0, -0.05), BODY_RADIUS, 0.0);
        assert!((there.y + crate::walk::TOE).abs() < 1e-3, "{there}");
        let on_top = point(30.0, 0.1);
        assert_eq!(city.push_out(on_top, BODY_RADIUS, 0.75), on_top);
        // Up the ramp one walks: never a step higher than a leg lifts.
        let mut feet = 0.0;
        for step in 0..320_u16 {
            let at = point(-2.0 + 0.1 * f32::from(step), 3.0);
            let next = city.support(at, feet).height();
            assert!((next - feet).abs() < 0.08, "from {feet} to {next} at {at}");
            assert!(city.push_out(at, BODY_RADIUS, next).distance(at) < 1e-3);
            feet = next;
        }
        assert!((feet - 0.75).abs() < 1e-3);
        // Between two pieces of it there is nothing to stumble on.
        let across = city
            .obstacles()
            .iter()
            .filter(|side| side.against == floor::Against::Feet)
            .filter(|side| (side.a.x - side.b.x).abs() < 0.01);
        assert_eq!(across.count(), 2);
    }

    #[test]
    fn a_road_bridge_has_parapets_over_the_water_and_none_over_the_land() {
        let mut parts = empty();
        parts.areas.extend(Area::new(
            ElementId(4),
            AreaKind::Water,
            rectangle((-10.0, 10.0), (-40.0, 40.0)),
            Vec::new(),
            None,
        ));
        let line = vec![point(-30.0, 0.0), point(30.0, 0.0)];
        parts.streets.extend(Street::new(
            ElementId(5),
            line,
            StreetKind::Local,
            Some(6.0),
            Some(Paving::Asphalt),
            None,
            true,
        ));
        let city = City::new(parts).expect("a place");
        // Off the side of the roadway: over the land yes, over the water no.
        for (x, free) in [(-20.0, true), (0.0, false), (20.0, true)] {
            for y in [2.9, -2.9] {
                assert_eq!(city.is_free(point(x, y), BODY_RADIUS), free, "{x},{y}");
            }
        }
        // The body stops at the inner face, where the parapet is drawn.
        let there = city.push_out(point(0.0, 2.6), BODY_RADIUS, 0.0);
        assert!((there.y - (3.0 - PARAPET.1 - BODY_RADIUS)).abs() < 1e-3);
    }

    #[test]
    fn a_bench_is_as_long_as_it_is_drawn() {
        let bench = Prop {
            id: ElementId(6),
            kind: PropKind::Bench,
            at: Vec2::ZERO,
        };
        let mut parts = empty();
        parts.props = vec![bench];
        let city = City::new(parts).expect("a place");
        let along = bench_along(&bench);
        let across = Vec2::new(-along.y, along.x);
        assert!(!city.is_free(along * 1.1, BODY_RADIUS));
        assert!(city.is_free(along * 1.2, BODY_RADIUS));
        assert!(city.is_free(across * 0.6, BODY_RADIUS));
        // One of stone lies the way it was told: here it runs east.
        let bench = Prop {
            kind: PropKind::StoneBench(90),
            ..bench
        };
        assert!(bench_along(&bench).distance(Vec2::X) < 1e-4);
        let mut parts = empty();
        parts.props = vec![bench];
        let city = City::new(parts).expect("a place");
        assert!(!city.is_free(Vec2::X * 1.2, BODY_RADIUS));
        assert!(city.is_free(Vec2::Y * 0.6, BODY_RADIUS));
    }
}
