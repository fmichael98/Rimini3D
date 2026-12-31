//! The check that nobody sees into a building: wherever there is open air
//! before a wall, a wall is drawn.
//!
//! A house is a shell of flat sheets that show on one side only. Where one
//! of them is missing (a wall taken for a party wall, and the house next
//! door is an open hall; a piece cut away and not closed again) one looks
//! through the house at what is behind it. So one looks straight at every
//! wall, a foot along and a metre up at a time, from half a metre outside:
//! within a few steps there has to be something that shows its face.
//!
//! What is open on purpose is known to who walks there
//! ([`rimini_domain::floor::access_of`]): the arches of a portico, the way
//! under a room over a passage. Nobody looks from inside a closed neighbour,
//! nor at the height of its roof; over it one does, from across the street.
//!
//! (The free edges of the mesh say nothing here: walls, frames and roofs are
//! sheets of their own, laid one on the other and never sewn together, and
//! every one of them ends in free edges.)

use glam::Vec2;
use rimini_domain::city::{Building, BuildingKind, City, ElementId};
use rimini_domain::floor::{Gap, access_of};
use rimini_domain::shape::{Aabb, distance_to_segment};

use super::gaze::{self, Gaze, MOST};
use crate::mesh::World;

/// Metres between two looks, along a wall and up it: along it closely, for a
/// gap a foot wide is seen from the other side of a square.
const EVERY: (f32, f32) = (0.25, 1.0);
/// How far outside a wall one looks from, in metres: from the first place
/// that is clear of what stands against it.
const FROM: [f32; 3] = [0.5, 0.8, 1.2];
/// How far from a wall one is clear of its plinth and its frames, in metres.
const CLEAR: f32 = 0.25;
/// How far one looks: windows and doors are set back, a balcony more.
const REACH: f32 = 3.2;
/// What is left out at the foot of a wall and under its eaves, in metres.
const MARGIN: (f32, f32) = (0.6, 0.4);
/// The least length of wall that is looked at, in metres.
const SHORTEST: f32 = 0.6;
/// Up to here a wall over the arches of a portico is not told from them.
const OVER_ARCHES: f32 = 10.0;

/// A place where one looks into a building.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hole {
    /// The building.
    pub building: ElementId,
    /// Where on its wall.
    pub at: Vec2,
    /// How high above the sea.
    pub height: f32,
    /// How high above the ground before it.
    pub above: f32,
}

/// What the check found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Walls {
    /// The places where nothing is drawn: a quarter of a square metre each.
    pub holes: Vec<Hole>,
    /// How many looks were taken.
    pub looked: usize,
}

/// The looks at one place along a wall, one over the other.
#[derive(Debug, Clone, Copy)]
struct Column {
    building: ElementId,
    at: Vec2,
    ground: f32,
    gaze: Gaze,
}

/// How high what is open of a building reaches at a point where one can
/// stand under it, over the level it stands at.
fn open_up_to(building: &Building, point: Vec2) -> f32 {
    if let Some(hall) = building.loggia() {
        return hall.measures().heights.impost;
    }
    let portico = building.seen().and_then(|(_, seen)| seen.portico());
    if let Some(portico) = portico.filter(|portico| portico.is_over(point)) {
        return portico.height();
    }
    building
        .front()
        .map_or(0.0, |front| front.floor() + front.springing())
}

/// Whether somebody could look from a point outside a wall, at a height
/// above the sea: there, and a little nearer to the wall, nothing stands.
fn in_the_open(city: &City, building: ElementId, (from, out): (Vec2, Vec2), height: f32) -> bool {
    let is_open = |point: Vec2| {
        let here = Aabb {
            min: point,
            max: point,
        };
        let near = city.buildings_in(here.grown(0.01));
        near.into_iter()
            .filter(|other| other.covers(point) && other.kind() != BuildingKind::Canopy)
            .all(|other| {
                let over = height - rimini_domain::standing::level(city.terrain(), other);
                // Over its roof, or under a room over a passage; under a house
                // that stands on the ground there is only ground.
                if over > other.wall_top_near(point) + other.roof_height().unwrap_or(0.0) {
                    return true;
                }
                if over < other.base() {
                    return other.base() > 0.0;
                }
                other.id() != building
                    && city.is_free(point, 0.05)
                    && over < open_up_to(other, point) - 0.3
            })
    };
    is_open(from) && is_open(from - out * CLEAR)
}

/// Where one looks at a wall from: `at` is on it, `out` leads out of it.
/// What stands closer to it than the first place hides its foot and shows a
/// wall of its own: one looks at that from outside it, not from inside.
fn before(city: &City, at: Vec2, out: Vec2) -> Vec2 {
    let taken = |far: f32| {
        city.building_at(at + out * far)
            .is_some_and(|other| other.kind() != BuildingKind::Canopy)
    };
    let clear = |far: &&f32| !taken(**far) && !taken(**far - CLEAR);
    at + out * FROM.iter().find(clear).unwrap_or(&FROM[0])
}

/// Whether a wall is open on purpose at a place. An arch rises over the head
/// of its passage by half its width.
fn is_a_way_in(gaps: &[Gap], at: Vec2, over: f32) -> bool {
    gaps.iter().any(|gap| {
        let head = gap.head.map(|head| head + gap.a.distance(gap.b) * 0.5);
        distance_to_segment(at, gap.a, gap.b) < 0.4 && over < head.unwrap_or(OVER_ARCHES) + 0.3
    })
}

/// Whether a side of a theatre is open on purpose at a place: in front of
/// the wall of its arches there are only columns, on both storeys.
fn is_among_columns(building: &Building, at: Vec2, out: Vec2) -> bool {
    building.playhouse().is_some_and(|house| {
        let measures = house.measures();
        let depth = (measures.foot - at).dot(measures.towards);
        out.dot(measures.towards).abs() < 0.5 && depth < measures.facade.wall
    })
}

/// How high one looks at a front wrapped in marble where it is not a wall as
/// high as the church: the ends of the plinth before it have only air over
/// them, and what is set back is under the great arch, inside the wall above
/// it.
fn before_or_under_its_arch(building: &Building, at: Vec2, out: Vec2) -> Option<f32> {
    let church = building.basilica()?;
    let measures = church.measures();
    let from_it = at - measures.foot;
    let before = from_it.dot(measures.towards);
    if before > -0.1 {
        let sideways = out.dot(measures.towards).abs() < 0.5;
        return sideways.then_some(measures.heights.plinth);
    }
    let arch = &measures.front.arches[1];
    let aside = from_it.dot(church.along()) - arch.axis;
    let set_back = before > -measures.shell.recess - 0.1 && aside.abs() < arch.radius + 0.2;
    let round = (arch.radius * arch.radius - aside * aside).max(0.0).sqrt();
    set_back.then_some(arch.springing + round)
}

/// The looks at every wall of a building.
fn columns_of(city: &City, building: &Building, window: Option<Aabb>, columns: &mut Vec<Column>) {
    // An open hall has no walls, and a roof on posts neither.
    if building.kind() == BuildingKind::Canopy || building.loggia().is_some() {
        return;
    }
    let level = rimini_domain::standing::level(city.terrain(), building);
    // Under the arches of a church wrapped in marble the wall is that of the
    // old church inside it, as far back as was measured.
    let set_back = building.basilica().map_or(0.0, |church| {
        let measures = church.measures();
        measures.shell.half - measures.old.half
    });
    let gaps = access_of(building, building.eaves(), city.terrain())
        .map_or_else(Vec::new, |(access, _)| access.gaps);
    let yards = building
        .courtyards()
        .iter()
        .flat_map(|yard| yard.edges().map(|(a, b)| (b, a)));
    for (a, b) in building.outline().edges().chain(yards) {
        let long = a.distance(b);
        if long < SHORTEST {
            continue;
        }
        let along = (b - a) / long;
        let out = Vec2::new(along.y, -along.x);
        let count = (long / EVERY.0).round().max(1.0);
        let mut step = 0.5;
        while step < count {
            let at = a.lerp(b, step / count);
            step += 1.0;
            let from = before(city, at, out);
            let away = window.is_some_and(|window| !window.contains(at));
            if away || is_among_columns(building, at, out) {
                continue;
            }
            let ground = city.ground(from);
            let low = (level + building.base()).max(ground) + MARGIN.0;
            let wall = before_or_under_its_arch(building, at, out)
                .unwrap_or_else(|| building.wall_top_near(from));
            let top = level + wall - MARGIN.1;
            let mut asked = 0_u64;
            for place in 0..MOST {
                let height = low + place as f32 * EVERY.1;
                if height > top {
                    break;
                }
                if !is_a_way_in(&gaps, at, height - level)
                    && in_the_open(city, building.id(), (from, out), height)
                {
                    asked |= 1 << place;
                }
            }
            if asked != 0 {
                columns.push(Column {
                    building: building.id(),
                    at,
                    ground,
                    gaze: Gaze {
                        from,
                        ahead: -out,
                        reach: REACH + set_back,
                        low,
                        every: EVERY.1,
                        asked,
                        seen: 0,
                    },
                });
            }
        }
    }
}

/// Takes back the looks that met nothing because they start inside masonry,
/// where nobody can be: in a moulding that turns the corner, or in the pier
/// of a portico (who walks there is stopped by its sides, and nothing says
/// what is between them). Looking away from the wall, or along it, the first
/// thing they meet shows them its back.
fn leave_out_who_is_in_a_wall(city: &City, world: &World, looks: &mut [Gaze]) {
    /// No moulding stands out more than this, in metres.
    const PROUD: f32 = 0.5;
    let mut doubtful = Vec::new();
    let mut around = Vec::new();
    for (index, look) in looks.iter().enumerate() {
        if look.open().next().is_none() {
            continue;
        }
        let in_a_portico = city.building_at(look.from).is_some();
        let away = if in_a_portico { REACH } else { PROUD };
        let aside = look.ahead.perp();
        for (ahead, reach) in [(-look.ahead, away), (aside, PROUD), (-aside, PROUD)] {
            doubtful.push(index);
            around.push(Gaze {
                ahead,
                reach,
                ..*look
            });
        }
    }
    for (index, within) in doubtful.into_iter().zip(gaze::from_within(world, &around)) {
        if let Some(look) = looks.get_mut(index) {
            look.asked &= !within;
        }
    }
}

/// Looks at the walls of every building of the city, or of a window of it.
pub fn check(city: &City, world: &World, window: Option<Aabb>) -> Walls {
    let mut columns = Vec::new();
    for building in city.buildings() {
        let near = window.is_none_or(|window| window.overlaps(&building.outline().bounds()));
        if near {
            columns_of(city, building, window, &mut columns);
        }
    }
    let mut looks: Vec<Gaze> = columns.iter().map(|column| column.gaze).collect();
    gaze::take(world, &mut looks);
    leave_out_who_is_in_a_wall(city, world, &mut looks);
    let mut found = Walls::default();
    for (column, look) in columns.iter().zip(&looks) {
        found.looked += look.asked.count_ones() as usize;
        found.holes.extend(look.open().map(|place| Hole {
            building: column.building,
            at: column.at,
            height: look.height(place),
            above: look.height(place) - column.ground,
        }));
    }
    found
}

#[cfg(test)]
mod tests {
    use rimini_domain::fixtures::{district_parts, hilly_district_parts};
    use rimini_domain::floor::fixtures::{sloping_square_parts, square_parts};

    use super::*;
    use crate::build;

    fn told(found: &Walls) -> Vec<String> {
        let line = |hole: &Hole| {
            format!(
                "{:?} {:.2},{:.2} at {:.2}, {:.1} up",
                hole.building, hole.at.x, hole.at.y, hole.height, hole.above
            )
        };
        found.holes.iter().take(16).map(line).collect()
    }

    #[test]
    fn nobody_sees_into_the_houses_of_a_district_or_into_the_palaces_of_a_square() {
        for parts in [
            district_parts(),
            hilly_district_parts(),
            square_parts(),
            sloping_square_parts(),
        ] {
            let city = City::new(parts).expect("a city");
            let found = check(&city, &build(&city), None);
            assert!(found.looked > 500, "{}", found.looked);
            assert!(
                found.holes.is_empty(),
                "{} of {}: {:#?}",
                found.holes.len(),
                found.looked,
                told(&found)
            );
        }
    }

    #[test]
    fn a_church_wrapped_in_marble_is_closed_behind_its_arches_and_over_its_plinth() {
        use rimini_domain::basilica::example;
        use rimini_domain::city::BuildingSpec;

        let spec = example();
        let foot = spec.foot;
        let plan = [(-20.0, 0.0), (20.0, 0.0), (20.0, 60.0), (-20.0, 60.0)];
        let plan = plan.map(|(x, y)| foot + Vec2::new(x, y)).to_vec();
        let mut church = BuildingSpec::new(ElementId(9003), plan, BuildingKind::Church);
        church.basilica = Some(spec);
        let mut parts = square_parts();
        parts.buildings = vec![Building::new(church).expect("a church")];
        let city = City::new(parts).expect("a city");
        let found = check(&city, &build(&city), None);
        assert!(found.looked > 1000, "{}", found.looked);
        assert!(
            found.holes.is_empty(),
            "{}: {:#?}",
            found.holes.len(),
            told(&found)
        );
    }

    #[test]
    fn a_wall_that_is_not_drawn_is_found() {
        let whole = City::new(district_parts()).expect("a city");
        let mut parts = district_parts();
        let missing = parts.buildings.remove(0);
        let without = City::new(parts).expect("a city");
        let found = check(&whole, &build(&without), None);
        assert!(found.holes.len() > 10, "{}", found.holes.len());
        let of_it = |hole: &&Hole| hole.building == missing.id();
        assert!(found.holes.iter().filter(of_it).count() > 10);
    }

    /// A house against the end of the front of a market hall: beside it runs
    /// the lane, open under the arch of the front.
    fn beside_a_hall() -> City {
        use rimini_domain::city::BuildingSpec;
        use rimini_domain::fixtures::small_hall;

        let plan = |corners: [(f32, f32); 4]| corners.map(|(x, y)| Vec2::new(x, y)).to_vec();
        let mut hall = BuildingSpec::new(
            ElementId(9001),
            plan([(-6.0, 0.0), (6.0, 0.0), (6.0, 21.0), (-6.0, 21.0)]),
            BuildingKind::Civic,
        );
        hall.loggia = Some(small_hall());
        let mut house = BuildingSpec::new(
            ElementId(9002),
            plan([(6.52, 0.0), (16.0, 0.0), (16.0, 14.0), (6.52, 14.0)]),
            BuildingKind::House,
        );
        house.eaves = Some(9.0);
        let mut parts = square_parts();
        parts.buildings = [hall, house]
            .map(|spec| Building::new(spec).expect("a building"))
            .to_vec();
        City::new(parts).expect("a city")
    }

    /// Two houses in a row on a square that slopes: the one downhill is low,
    /// and stands ninety centimetres lower.
    fn on_a_slope() -> City {
        use rimini_domain::city::{BuildingSpec, RoofShape};

        let house = |id, from: f32, eaves: f32| {
            let corners = [(from, 0.0), (from + 60.0, 0.0), (from + 60.0, 12.0)];
            let outline = corners.into_iter().chain([(from, 12.0)]);
            let mut spec = BuildingSpec::new(
                ElementId(id),
                outline.map(|(x, y)| Vec2::new(x, y)).collect(),
                BuildingKind::House,
            );
            spec.eaves = Some(eaves);
            spec.roof = Some(RoofShape::Flat);
            Building::new(spec).expect("a house")
        };
        let mut parts = sloping_square_parts();
        parts.buildings = vec![house(9001, -60.0, 4.9), house(9002, 0.0, 9.0)];
        City::new(parts).expect("a city")
    }

    #[test]
    fn a_wall_shows_down_to_the_roof_of_a_house_that_stands_lower() {
        let city = on_a_slope();
        let level = |id| {
            let mut all = city.buildings().iter();
            let building = all.find(|building| building.id() == ElementId(id));
            rimini_domain::standing::level(city.terrain(), building.expect("a house"))
        };
        assert!(level(9002) - level(9001) > 0.8);
        let found = check(&city, &build(&city), None);
        assert_eq!(found.holes.len(), 0, "{:#?}", told(&found));
    }

    #[test]
    fn an_open_hall_hides_nothing_of_the_house_beside_it() {
        let city = beside_a_hall();
        let found = check(&city, &build(&city), None);
        assert!(found.looked > 300, "{}", found.looked);
        assert_eq!(found.holes.len(), 0, "{:#?}", told(&found));
    }
}
