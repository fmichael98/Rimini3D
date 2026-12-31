//! The check that what stands touches the ground: steps, plinths, piers,
//! walls, benches, monuments.
//!
//! It looks at what is drawn and at nothing else. The foot of a thing is the
//! lower side of every upright face near the height one stands at; along the
//! whole of it, every half metre and at its ends, something has to be there
//! to carry it: the ground, a floor, a wall that goes on down. Where nothing
//! is, light shows under the thing: it **hangs** ([`Rest::Hangs`]), by as
//! much as there is to what lies below. And just outside every foot that is
//! in the ground a surface has to be drawn: where there is none one looks
//! down between the paving and the thing, a **slit** ([`Rest::Slit`]).
//!
//! What one stands on is solid down to the ground, and has to be seen so:
//! where a floor ends in the air (the end of a flight of steps, the side of
//! a podium) its side is looked at from top to bottom, and where nothing is
//! drawn it is **open** ([`Rest::Open`]).
//!
//! The top of a step, a plinth or a floor that lies under the ground, where
//! it should be seen, is **sunk** ([`Rest::Sunk`]).

use std::collections::{HashMap, HashSet};

use glam::{Vec2, Vec3};
use rimini_domain::city::{AreaKind, City};
use rimini_domain::floor::Under;
use rimini_domain::matter::Matter;
use rimini_domain::shape::Aabb;

use super::gaze::{self, Gaze};
use super::{Drawn, cell_of, distance_on_the_plan};
use crate::mesh::World;

/// Under this, in metres, what hangs is not seen to hang.
pub const HANGING: f32 = 0.02;
/// Under this, in metres, what is sunk is a step a little lower, and what is
/// open a floor drawn a little lower than it is.
pub const SINKING: f32 = 0.05;
/// Higher than this over what lies below, in metres, a thing is meant to
/// hang: the seat of a bench, a sill, a rail.
const MEANT_TO: f32 = 0.3;
/// Deeper than this under the ground, in metres, nobody meant it to be seen.
const BURIED: f32 = 0.6;
/// How far from its foot, in metres, what carries a thing may be, seen from
/// above: a moulding stands out of the wall it is on.
const BESIDE: f32 = 0.12;
/// A piece lower than this, in metres, on a wall that goes on down is a
/// ledge (a sill, a string course): the wall within [`LEDGE_OUT`] carries it.
const LEDGE: f32 = 0.3;
/// See [`LEDGE`].
const LEDGE_OUT: f32 = 0.4;
/// Iron thinner than this, in metres, is a rail between two posts.
const RAIL: f32 = 0.1;
/// How far outside a foot its ground is looked for, in metres.
const OUTSIDE: f32 = 0.03;
/// Metres between two looks along a foot.
const EVERY: f32 = 0.5;

/// What is wrong with a foot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rest {
    /// Nothing carries it: one sees light under it.
    Hangs,
    /// The ground covers what should be seen of it.
    Sunk,
    /// The paving stops short of it.
    Slit,
    /// The side of a floor is not closed down to the ground.
    Open,
}

impl Rest {
    /// Every one, in the order of a report.
    pub const ALL: [Self; 4] = [Self::Hangs, Self::Sunk, Self::Slit, Self::Open];
}

/// A place where a thing does not rest as it should.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loose {
    /// What is wrong.
    pub rest: Rest,
    /// Where, on the plan.
    pub at: Vec2,
    /// How high its foot (or its top, if it is sunk) is, above the sea.
    pub height: f32,
    /// By how much, in metres; for a slit, how deep one looks.
    pub by: f32,
    /// What the thing is made of.
    pub matter: Matter,
}

/// What the check found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rests {
    /// The places where something is wrong.
    pub loose: Vec<Loose>,
    /// How many feet, and how many tops, were looked at.
    pub looked: (usize, usize),
    /// How many looks were taken at the sides of floors.
    pub sides: usize,
}

impl Rests {
    /// How many of a kind.
    pub fn count(&self, rest: Rest) -> usize {
        self.loose.iter().filter(|one| one.rest == rest).count()
    }
}

/// One look at the foot of an upright face.
#[derive(Debug, Clone, Copy)]
struct Look {
    at: Vec2,
    /// Where the ground outside it is looked for.
    out: Vec2,
    foot: f32,
    matter: Matter,
    /// It is a ledge, if there is a wall behind it.
    thin: bool,
    /// Something goes on below it, or it is in the ground.
    carried: bool,
    /// The highest surface under it that is lower than it.
    below: f32,
    /// A surface is drawn just outside, no lower than the foot.
    met: bool,
    /// The highest surface just outside, lower than the foot.
    outside: f32,
}

/// The looks, sorted into cells of the plan.
#[derive(Debug, Default)]
struct Looks {
    all: Vec<Look>,
    cells: HashMap<(i32, i32), Vec<u32>>,
}

impl Looks {
    fn push(&mut self, look: Look) {
        let cell = cell_of(look.at);
        self.cells
            .entry(cell)
            .or_default()
            .push(self.all.len() as u32);
        self.all.push(look);
    }
}

/// Whether what is before a foot is water.
fn over_water(city: &City, look: &Look) -> bool {
    let away = (look.out - look.at).normalize_or_zero();
    city.areas()
        .iter()
        .filter(|area| area.kind() == AreaKind::Water)
        .any(|area| {
            [0.0, 0.6, 1.5]
                .iter()
                .any(|far| area.covers(look.out + away * *far))
        })
}

/// The least drop at the end of a floor, in metres, that is looked at:
/// lower, it is a step like the others.
const DROP: f32 = 0.25;
/// Metres between two looks along the side of a floor.
const ALONG: f32 = 0.25;
/// How far outside the side of a floor one looks from, and how far behind it
/// what closes it may be, in metres.
const BESIDE_A_FLOOR: (f32, f32) = (0.35, 0.2);
/// In how many places, one over the other, a side is looked at.
const PLACES: u8 = 8;

/// One look at the side of a floor, from the ground beside it to its top.
#[derive(Debug, Clone, Copy)]
struct Side {
    at: Vec2,
    low: f32,
    top: f32,
    matter: Matter,
    gaze: Gaze,
}

/// The looks along the sides of the solid floors that end in the air.
fn sides_of_floors(city: &City, window: Option<Aabb>) -> Vec<Side> {
    let mut sides = Vec::new();
    for floor in city.floors() {
        if floor.under() != Under::Solid {
            continue;
        }
        for (a, b) in floor.outline().edges() {
            let along = (b - a).normalize_or_zero();
            let out = Vec2::new(along.y, -along.x);
            let count = (a.distance(b) / ALONG).ceil().max(1.0);
            let mut step = 0.5;
            while step < count {
                let at = a.lerp(b, step / count);
                step += 1.0;
                let low = city.standing(at + out * 0.06).height();
                if floor.height() - low < DROP
                    || window.is_some_and(|window| !window.contains(at))
                    || city.standing(at - out * 0.06).height() > floor.height() + 0.01
                    || !city.is_free(at + out * 0.4, 0.1)
                {
                    continue;
                }
                let every = (floor.height() - low) / f32::from(PLACES);
                sides.push(Side {
                    at,
                    low,
                    top: floor.height(),
                    matter: floor.matter(),
                    gaze: Gaze {
                        from: at + out * BESIDE_A_FLOOR.0,
                        ahead: -out,
                        reach: BESIDE_A_FLOOR.0 + BESIDE_A_FLOOR.1,
                        low: low + every * 0.5,
                        every,
                        asked: (1 << PLACES) - 1,
                        seen: 0,
                    },
                });
            }
        }
    }
    sides
}

/// Whether the sides of the floors are drawn, from the ground to their top.
fn open_sides(city: &City, world: &World, window: Option<Aabb>, found: &mut Rests) {
    let sides = sides_of_floors(city, window);
    let mut looks: Vec<Gaze> = sides.iter().map(|side| side.gaze).collect();
    gaze::take(world, &mut looks);
    found.sides = sides.len();
    for (side, look) in sides.iter().zip(&looks) {
        let open = look.open().count();
        let by = (side.top - side.low) * open as f32 / f32::from(PLACES);
        if by > SINKING {
            found.loose.push(Loose {
                rest: Rest::Open,
                at: side.at,
                height: side.top,
                by,
                matter: side.matter,
            });
        }
    }
}

/// The matters that do not stand on the ground, or are the ground.
fn stands(matter: Matter) -> bool {
    !matches!(
        matter,
        Matter::Foliage
            | Matter::Water
            | Matter::Glass
            | Matter::Asphalt
            | Matter::Gravel
            | Matter::Earth
    )
}

/// The lower side of an upright triangle, if it has one: the two corners
/// under the third.
fn foot_of(drawn: &Drawn) -> Option<(Vec3, Vec3)> {
    if drawn.up.abs() > 0.4 {
        return None;
    }
    let corners = drawn.corners;
    (0..3).find_map(|index| {
        let (a, b, c) = (
            corners[index],
            corners[(index + 1) % 3],
            corners[(index + 2) % 3],
        );
        let long = Vec2::new(a.x - b.x, a.z - b.z).length();
        let level = (a.y - b.y).abs() <= long * 0.3;
        (long > 0.04 && level && c.y > a.y.max(b.y) + 0.01).then_some((a, b))
    })
}

/// Looks along the foot of a triangle, where it is near the height one
/// stands at beside it.
fn look_along(city: &City, drawn: &Drawn, window: Option<Aabb>, looks: &mut Looks) {
    let Some((a, b)) = foot_of(drawn) else {
        return;
    };
    let normal = (drawn.corners[1] - drawn.corners[0]).cross(drawn.corners[2] - drawn.corners[0]);
    let out = Vec2::new(normal.x, -normal.z).normalize_or_zero();
    let top = drawn.corners.iter().fold(a.y, |top, c| top.max(c.y));
    let high = top - a.y.min(b.y);
    if drawn.matter == Matter::Iron && high < RAIL {
        return;
    }
    let long = Vec2::new(a.x - b.x, a.z - b.z).length();
    let count = (long / EVERY).ceil().max(1.0);
    let mut step = 0.0;
    while step < count {
        let share = ((step + 0.5) / count).clamp(0.05, 0.95);
        step += 1.0;
        let point = a.lerp(b, share);
        let at = Vec2::new(point.x, -point.z);
        if window.is_some_and(|window| !window.contains(at)) {
            continue;
        }
        // Only what somebody can come and look at: not the party wall
        // between two houses, nor what is under a floor.
        let beside = at + out * 0.3;
        if !city.is_free(beside, 0.1) {
            continue;
        }
        let near = at + out * OUTSIDE;
        let feet = city.standing(near).height();
        if !(feet - 1.0..feet + 3.5).contains(&point.y) {
            continue;
        }
        looks.push(Look {
            at,
            out: near,
            foot: point.y,
            matter: drawn.matter,
            thin: high < LEDGE,
            carried: false,
            below: f32::NEG_INFINITY,
            met: false,
            outside: f32::NEG_INFINITY,
        });
    }
}

/// Lets a triangle carry the feet near it.
fn carry(drawn: &Drawn, looks: &mut Looks) {
    if drawn.matter == Matter::Foliage {
        return;
    }
    let plan = drawn.plan();
    let low = plan[0].min(plan[1]).min(plan[2]) - LEDGE_OUT;
    let high = plan[0].max(plan[1]).max(plan[2]) + LEDGE_OUT;
    let heights = drawn.corners.map(|corner| corner.y);
    let lowest = heights[0].min(heights[1]).min(heights[2]);
    let highest = heights[0].max(heights[1]).max(heights[2]);
    let (from, to) = (cell_of(low), cell_of(high));
    for column in from.0..=to.0 {
        for row in from.1..=to.1 {
            let Some(cell) = looks.cells.get(&(column, row)) else {
                continue;
            };
            for index in cell {
                let Some(look) = looks.all.get_mut(*index as usize) else {
                    continue;
                };
                bear(drawn, (lowest, highest), look);
            }
        }
    }
}

/// What one triangle does for one foot.
fn bear(drawn: &Drawn, (lowest, highest): (f32, f32), look: &mut Look) {
    if drawn.up > 0.5 {
        for (point, outside) in [(look.at, false), (look.out, true)] {
            let Some(over) = drawn.height_over(point) else {
                continue;
            };
            if outside {
                if over >= look.foot - HANGING {
                    look.met = true;
                } else {
                    look.outside = look.outside.max(over);
                }
            }
            // Level with it, it carries it; higher, it is what the thing
            // stands in only if it is outside too: else it is its own top.
            let reach = if outside { 2.0 } else { HANGING };
            if over >= look.foot - HANGING && over <= look.foot + reach {
                look.carried = true;
            } else if over < look.foot {
                look.below = look.below.max(over);
            }
        }
    }
    if drawn.up > 0.95 {
        return;
    }
    // A wall, or the shaft under a moulding, that goes on lower down.
    if !look.carried
        && lowest < look.foot - HANGING
        && highest > look.foot - HANGING
        && distance_on_the_plan(look.at, &drawn.between(look.foot - 0.3, look.foot + 0.05))
            <= if look.thin { LEDGE_OUT } else { BESIDE }
    {
        look.carried = true;
    }
}

/// A top that should be seen and lies under the ground.
fn sunk(city: &City, drawn: &Drawn, window: Option<Aabb>, found: &mut Rests) {
    let stone = matches!(
        drawn.matter,
        Matter::Stone | Matter::Marble | Matter::Paving | Matter::Brick | Matter::Bronze
    );
    if drawn.up < 0.95 || !stone {
        return;
    }
    let middle = (drawn.corners[0] + drawn.corners[1] + drawn.corners[2]) / 3.0;
    let at = Vec2::new(middle.x, -middle.z);
    if window.is_some_and(|window| !window.contains(at)) || !city.is_free(at, 0.1) {
        return;
    }
    let deep = city.ground(at) - middle.y;
    // What is laid on the ground follows it to a hair.
    if deep.abs() < 1e-3 {
        return;
    }
    found.looked.1 += 1;
    // (A carriageway is a kerb lower than the ground, on purpose.)
    let kerb = (deep - rimini_domain::city::KERB).abs() < 0.01;
    if deep > SINKING && deep < BURIED && !kerb {
        found.loose.push(Loose {
            rest: Rest::Sunk,
            at,
            height: middle.y,
            by: deep,
            matter: drawn.matter,
        });
    }
}

/// Every triangle of the world, but for the dirt that lies on the others.
pub(super) fn each(world: &World, mut with: impl FnMut(&Drawn)) {
    for (_, chunk) in world.chunks() {
        for (_, matter, mesh) in chunk.pieces().filter(|(surface, ..)| !surface.is_film()) {
            for corners in mesh.indices.as_chunks::<3>().0 {
                if let Some(drawn) = Drawn::of(mesh, *corners, matter) {
                    with(&drawn);
                }
            }
        }
    }
}

/// Looks at what stands in the city, or in a window of it.
pub fn check(city: &City, world: &World, window: Option<Aabb>) -> Rests {
    let mut found = Rests::default();
    let mut looks = Looks::default();
    each(world, |drawn| {
        if stands(drawn.matter) {
            look_along(city, drawn, window, &mut looks);
        }
        sunk(city, drawn, window, &mut found);
    });
    found.looked.0 = looks.all.len();
    open_sides(city, world, window, &mut found);
    each(world, |drawn| carry(drawn, &mut looks));
    let mut told = HashSet::new();
    for look in &looks.all {
        let gap = look.foot - look.below.max(look.outside);
        let ground = city.standing(look.out).height();
        let (rest, by) = if look.foot < ground - HANGING {
            // In the ground: a surface has to come up to it outside.
            if look.met {
                continue;
            }
            let deep = (ground - look.outside).min(9.0);
            // The side of a kerb: the asphalt is lower, on purpose. And a
            // quay has water before it, not a slit.
            if deep < rimini_domain::city::KERB + 0.03 || over_water(city, look) {
                continue;
            }
            (Rest::Slit, deep)
        } else if !look.carried && (HANGING..=MEANT_TO).contains(&gap) {
            (Rest::Hangs, gap)
        } else {
            continue;
        };
        // Two faces of one corner, two triangles of one foot: one place.
        let place = ((look.at.x * 5.0) as i32, (look.at.y * 5.0) as i32, rest);
        if told.insert(place) {
            found.loose.push(Loose {
                rest,
                at: look.at,
                height: look.foot,
                by,
                matter: look.matter,
            });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use rimini_domain::fixtures::hilly_district_parts;
    use rimini_domain::floor::fixtures::{sloping_square_parts, square_parts};

    use super::*;
    use crate::build;
    use crate::mesh::Surface;

    fn told(found: &Rests, rest: Rest) -> Vec<String> {
        let line = |one: &Loose| {
            format!(
                "{:?} {:.2},{:.2} at {:.2} by {:.2} {:?}",
                one.rest, one.at.x, one.at.y, one.height, one.by, one.matter
            )
        };
        let of_it = found.loose.iter().filter(|one| one.rest == rest);
        of_it.take(12).map(line).collect()
    }

    #[test]
    fn nothing_hangs_over_the_ground_of_a_square_or_of_a_district_on_a_hill() {
        for parts in [
            square_parts(),
            sloping_square_parts(),
            hilly_district_parts(),
        ] {
            let city = City::new(parts).expect("a city");
            let found = check(&city, &build(&city), None);
            assert!(found.looked.0 > 1000, "{:?}", found.looked);
            for rest in [Rest::Hangs, Rest::Slit, Rest::Open] {
                assert_eq!(found.count(rest), 0, "{:#?}", told(&found, rest));
            }
        }
    }

    #[test]
    fn a_block_over_the_ground_is_found_and_one_in_it_is_not() {
        let city = City::new(square_parts()).expect("a square");
        let at = (0..60_u8)
            .map(|step| Vec2::new(f32::from(step), -14.0))
            .find(|at| city.is_free(*at, 1.5))
            .expect("room on the square");
        let with = |foot: f32| {
            let mut world = build(&city);
            let base = rimini_domain::math::to_world(at, city.ground(at) + foot);
            world.chunk_at(at).surface(Surface::Marble).block(
                base,
                Vec3::X,
                Vec3::new(1.0, 1.0, 1.0),
                1.0,
                [1.0; 4],
            );
            check(&city, &world, None)
        };
        let hangs = with(0.12);
        let one = hangs
            .loose
            .iter()
            .find(|one| one.rest == Rest::Hangs)
            .expect("one sees light under it");
        assert!((one.by - 0.12).abs() < 0.01 && one.matter == Matter::Marble);
        assert_eq!(with(-0.2).count(Rest::Hangs), 0);
    }

    #[test]
    fn a_podium_nobody_closed_at_its_side_is_found() {
        use rimini_domain::floor::{Floor, Walkway};

        let plan = [(40.0, -20.0), (44.0, -20.0), (44.0, -16.0), (40.0, -16.0)]
            .map(|(x, y)| Vec2::new(x, y));
        let floor = Floor::new(plan, 0.9, Under::Solid, Matter::Stone).expect("a podium");
        let mut parts = square_parts();
        parts.walkways = vec![Walkway::platform(floor)];
        let with = City::new(parts).expect("a square");
        let without = City::new(square_parts()).expect("a square");
        // Drawn whole it is closed; where it is not drawn, open all round.
        assert_eq!(check(&with, &build(&with), None).count(Rest::Open), 0);
        let open = check(&with, &build(&without), None);
        assert!(open.count(Rest::Open) > 40);
        assert!(open.loose.iter().any(|one| (one.by - 0.9).abs() < 0.05));
    }

    #[test]
    fn a_theatre_closes_its_steps_at_both_ends() {
        use rimini_domain::city::{Building, BuildingKind, BuildingSpec, ElementId};
        use rimini_domain::fixtures::small_theatre;

        let square = [Vec2::ZERO, Vec2::X * 9.0, Vec2::splat(9.0), Vec2::Y * 9.0];
        let mut spec = BuildingSpec::new(ElementId(9001), square.to_vec(), BuildingKind::Civic);
        let mut measures = small_theatre();
        measures.foot = Vec2::new(0.0, 60.0);
        // The wall of the arches as far behind the columns as in the real one.
        measures.facade.wall = measures.facade.lower.diameter * 0.5 + 1.4;
        spec.playhouse = Some(measures);
        let mut parts = sloping_square_parts();
        parts.buildings = vec![Building::new(spec).expect("a theatre")];
        let city = City::new(parts).expect("a square");
        let found = check(&city, &build(&city), None);
        assert!(found.sides > 10, "{}", found.sides);
        for rest in [Rest::Hangs, Rest::Slit, Rest::Open] {
            assert_eq!(found.count(rest), 0, "{:#?}", told(&found, rest));
        }
    }
}
