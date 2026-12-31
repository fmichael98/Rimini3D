//! The lights of the places nobody looked at by night.
//!
//! The map of Rimini has a street lamp here and there, and none in most of
//! the old town. Where nobody saw them they are put where whoever plans such
//! a plant puts them. It is a guess, and every one of them says so
//! ([`Known::Estimated`]): nobody draws a post by day for it.
//!
//! The measures are not invented. The town writes them in the public
//! projects of its new plants: poles of 8 m one every 20 m beside a road, of
//! 5 m along a cycle path, of 3 to 4 m in the green, all of them at 3000 K
//! (stadium and via Lagomaggio, via Coletti, viale Siracusa; the documents
//! are listed in `docs/DATI.md`). The street lamps the map does have say the
//! same: one every 18 to 24 m, on one side. In a square they stand as they do
//! in piazza Tre Martiri: rows of posts of 6 m, one every 18 m. A narrow
//! street of the old town has a lantern on a wall, now on one side now on the
//! other; a portico a lamp every other bay, as those of the Palazzo
//! dell'Arengo and of the theatre have.

use std::collections::BTreeMap;

use glam::Vec2;

use super::{Known, LAMP_REACH, LAMPLIGHT, Light, LightKind, LightSpec, TOWER_REACH};
use crate::city::{Area, AreaKind, City, Paving, Street, StreetKind};
use crate::rng::DetRng;
use crate::shape::{Aabb, distance_to_segment, ray_to_segment};

/// Lamps in a row: how many metres from one to the next, how near another
/// light may be, how high they hang, how far they reach.
struct Row {
    every: f32,
    apart: f32,
    height: f32,
    reach: f32,
}

/// Poles beside a road.
const ROAD: Row = Row {
    every: 20.0,
    apart: 16.0,
    height: 8.0,
    reach: 24.0,
};
/// Poles along a cycle path.
const CYCLE_PATH: Row = Row {
    every: 20.0,
    apart: 16.0,
    height: 5.0,
    reach: 18.0,
};
/// Low posts along the paths of a park.
const PARK: Row = Row {
    every: 20.0,
    apart: 16.0,
    height: 3.5,
    reach: 15.0,
};
/// Posts in the middle of a square.
const SQUARE: Row = Row {
    every: 18.0,
    apart: 14.0,
    height: 6.0,
    reach: LAMP_REACH,
};
/// Lanterns on the walls of a narrow street.
const LANTERNS: Row = Row {
    every: 26.0,
    apart: 17.0,
    height: 5.0,
    reach: LAMP_REACH,
};
/// Lamps under a portico.
const PORTICO: Row = Row {
    every: 10.0,
    apart: 9.0,
    height: 3.3,
    reach: 11.0,
};
/// How far below the eaves a lantern stays, and the lowest it hangs: a house
/// lower than that has none.
const UNDER_THE_EAVES: f32 = 0.7;
const LOWEST: f32 = 3.0;
/// How far from its wall the arm holds a lantern, in metres.
const ARM: f32 = 0.9;
/// How far from the edge of a road or a path a post stands, in metres.
const OFF_THE_EDGE: f32 = 0.7;
/// A road this wide has its lamps on poles whatever is beside it; one this
/// narrow never. A road wider than the last has them on both sides, one here
/// and one there. In metres.
const A_WIDE_ROAD: f32 = 7.0;
const A_ROAD: f32 = 5.5;
const TWO_SIDES: f32 = 9.0;
/// How far beyond the edge of a street the houses can be, in metres.
const TO_THE_WALL: f32 = 5.0;
/// A wall more askew than this to its street (the sine of the angle between
/// them) is the side of a house in a corner: no lantern hangs there.
const ASKEW: f32 = 0.5;
/// A square smaller than this, in m², is lit by the streets around it; one
/// smaller than the second by the lanterns on its walls.
const A_SQUARE: f32 = 400.0;
const A_LARGE_SQUARE: f32 = 1200.0;
/// How far inside its square a post stands, in metres.
const INSIDE: f32 = 4.0;
/// Where somebody saw floodlights by night he saw what else is lit there: no
/// lantern is guessed so near, in metres, and no post in the middle of a
/// square so near as the second.
const LOOKED_AT: f32 = 17.0;
const LOOKED_AT_THE_SQUARE: f32 = 32.0;
/// A mast over a roundabout or a car park lights it alone, so far.
const UNDER_A_TOWER: f32 = 33.0;
/// How far under a portico its lamps hang, in metres from its front.
const UNDER: f32 = 2.0;
/// So that lanterns and chimneys of the same number do not go together.
const SALT: u64 = 0x4C_41_4E_54_45_52_4E;
/// Side of the squares in which lights are looked for, in metres.
const CELL: f32 = 17.0;

/// Where the lights are, to ask who is near.
struct Lit(BTreeMap<(i32, i32), Vec<Vec2>>);

impl Lit {
    fn cell(at: Vec2) -> (i32, i32) {
        let cell = (at / CELL).floor();
        (cell.x as i32, cell.y as i32)
    }

    fn add(&mut self, at: Vec2) {
        self.0.entry(Self::cell(at)).or_default().push(at);
    }

    /// Whether a light is nearer than `reach` to a place: at most two cells
    /// ([`CELL`]).
    fn near(&self, at: Vec2, reach: f32) -> bool {
        let (column, row) = Self::cell(at);
        (row - 2..=row + 2)
            .flat_map(|row| (column - 2..=column + 2).map(move |column| (column, row)))
            .filter_map(|cell| self.0.get(&cell))
            .flatten()
            .any(|other| other.distance(at) < reach)
    }
}

/// The first wall one meets from a place of the street, going a way of the
/// plan, no farther than `reach`: where a lantern hangs on it, the way it
/// looks, how high.
fn on_the_wall(city: &City, from: Vec2, way: Vec2, reach: f32) -> Option<(Vec2, Vec2, f32)> {
    let area = Aabb::around([from, from + way * reach])?;
    let (distance, a, b, eaves) = city
        .buildings_in(area)
        .into_iter()
        .filter(|building| building.base() < LOWEST)
        .flat_map(|building| {
            building
                .outline()
                .edges()
                .map(move |(a, b)| (a, b, building.eaves()))
        })
        .filter_map(|(a, b, eaves)| Some((ray_to_segment(from, way, a, b)?, a, b, eaves)))
        .filter(|(distance, ..)| *distance <= reach)
        .min_by(|one, other| one.0.total_cmp(&other.0))?;
    let along = (b - a).try_normalize()?;
    if along.dot(way).abs() > ASKEW {
        return None;
    }
    let across = along.perp();
    let out = if across.dot(way) < 0.0 {
        across
    } else {
        -across
    };
    let height = LANTERNS.height.min(eaves - UNDER_THE_EAVES);
    (height >= LOWEST).then_some((from + way * distance + out * ARM, out, height))
}

/// Beside a road at a place of it, on one side: where a post stands, if the
/// ground there is free and no carriageway runs over it.
fn at_the_edge(city: &City, road: &Street, from: Vec2, side: Vec2) -> Option<Vec2> {
    let at = from + side * (road.width() * 0.5 + OFF_THE_EDGE);
    let on_a_road = city.streets().iter().any(|street| {
        let half = street.width() * 0.5;
        street.is_carriageway()
            && street.line().bounds().grown(half).contains(at)
            && street.line().distance_to(at) < half
    });
    (!on_a_road && city.is_free(at, 0.2)).then_some(at)
}

/// The places of a line where its lamps go, from its beginning.
fn stations(length: f32, every: f32) -> impl Iterator<Item = f32> {
    let count = (length / every).round().max(1.0);
    (0..count as u32).map(move |step| (step as f32 + 0.5) * length / count)
}

/// The places of a square for rows of posts, along its longest side.
fn rows(square: &Area) -> Vec<Vec2> {
    let outline = square.outline();
    let longest = outline
        .edges()
        .max_by(|one, other| one.0.distance(one.1).total_cmp(&other.0.distance(other.1)));
    let Some(along) = longest.and_then(|(a, b)| (b - a).try_normalize()) else {
        return Vec::new();
    };
    let across = along.perp();
    let span = |way: Vec2| {
        outline
            .points()
            .iter()
            .map(|point| point.dot(way))
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), at| {
                (low.min(at), high.max(at))
            })
    };
    let (long, wide) = (span(along), span(across));
    let places = stations(long.1 - long.0, SQUARE.every).flat_map(|far| {
        stations(wide.1 - wide.0, SQUARE.every)
            .map(move |off| along * (long.0 + far) + across * (wide.0 + off))
    });
    let at_the_side = |at: Vec2| {
        outline
            .edges()
            .any(|(a, b)| distance_to_segment(at, a, b) < INSIDE)
    };
    places
        .filter(|at| square.covers(*at) && !at_the_side(*at))
        .collect()
}

/// What is being lit: the lights so far, and those guessed.
struct Plan<'a> {
    city: &'a City,
    lit: Lit,
    looked_at: Lit,
    towers: Lit,
    lanterns: Vec<Light>,
}

impl Plan<'_> {
    /// Hangs a light, unless another one is near or somebody saw that there
    /// is none.
    fn put(&mut self, kind: LightKind, at: Vec2, height: f32, row: &Row) {
        if self.lit.near(at, row.apart)
            || self.looked_at.near(at, LOOKED_AT)
            || self.towers.near(at, UNDER_A_TOWER)
        {
            return;
        }
        let spec = LightSpec {
            kind,
            at,
            height,
            colour: LAMPLIGHT,
            reach: row.reach,
            known: Known::Estimated,
        };
        if let Ok(light) = Light::new(spec) {
            self.lit.add(at);
            self.lanterns.push(light);
        }
    }

    /// A square: posts in its middle, if it is large and nobody looked at
    /// it, and lanterns on the walls around it.
    fn square(&mut self, square: &Area) {
        if square.outline().area() >= A_LARGE_SQUARE {
            for at in rows(square) {
                if !self.looked_at.near(at, LOOKED_AT_THE_SQUARE) && self.city.is_free(at, 0.6) {
                    self.put(LightKind::Post, at, SQUARE.height, &SQUARE);
                }
            }
        }
        for (a, b) in square.outline().edges() {
            let Some(along) = (b - a).try_normalize() else {
                continue;
            };
            // Outlines turn to the left: outside is on the right.
            let outside = -along.perp();
            for station in stations(a.distance(b), LANTERNS.every) {
                let from = a + along * station - outside;
                let wall = on_the_wall(self.city, from, outside, TO_THE_WALL + 1.0);
                if let Some((at, out, height)) = wall {
                    self.put(LightKind::Wall { out, arm: None }, at, height, &LANTERNS);
                }
            }
        }
    }

    /// A street: lanterns on its walls, or poles at its edge where it is a
    /// wide road or has no walls.
    fn street(&mut self, street: &Street) {
        let road = street.is_carriageway() && !street.is_bridge() && street.width() >= A_ROAD;
        let wide = road && street.width() >= A_WIDE_ROAD;
        let every = if wide { ROAD.every } else { LANTERNS.every };
        let mut left = DetRng::new(street.id().0 ^ SALT).unit() < 0.5;
        for station in stations(street.line().length(), every) {
            let (from, along) = street.line().point_at(station);
            let side = if left { along.perp() } else { -along.perp() };
            left ^= !wide || street.width() >= TWO_SIDES;
            // Under a vault there is no wall to see.
            if self.city.building_at(from).is_some() {
                continue;
            }
            let pole = |ours: bool| {
                ours.then(|| {
                    at_the_edge(self.city, street, from, side)
                        .or_else(|| at_the_edge(self.city, street, from, -side))
                })
                .flatten()
            };
            if let Some(at) = pole(wide) {
                self.put(LightKind::Post, at, ROAD.height, &ROAD);
                continue;
            }
            let reach = street.width() * 0.5 + TO_THE_WALL;
            let wall = on_the_wall(self.city, from, side, reach)
                .or_else(|| on_the_wall(self.city, from, -side, reach));
            if let Some((at, out, height)) = wall {
                self.put(LightKind::Wall { out, arm: None }, at, height, &LANTERNS);
            } else if let Some(at) = pole(road) {
                self.put(LightKind::Post, at, ROAD.height, &ROAD);
            }
        }
    }

    /// A path one walks or cycles on, away from the houses: low posts.
    fn path(&mut self, path: &Street, row: &Row) {
        for station in stations(path.line().length(), row.every) {
            let (from, along) = path.line().point_at(station);
            let at = at_the_edge(self.city, path, from, along.perp())
                .or_else(|| at_the_edge(self.city, path, from, -along.perp()));
            if let Some(at) = at {
                self.put(LightKind::Post, at, row.height, row);
            }
        }
    }

    /// Lamps under the porticoes: wherever one walks under a house.
    fn porticoes(&mut self) {
        for building in self.city.buildings() {
            for (a, b) in building.outline().edges() {
                let Some(along) = (b - a).try_normalize() else {
                    continue;
                };
                let out = -along.perp();
                for station in stations(a.distance(b), PORTICO.every) {
                    let front = a + along * station;
                    let at = front - out * UNDER;
                    if building.covers(at)
                        && self.city.is_free(at, 0.3)
                        && self.city.is_free(front + out * UNDER, 0.3)
                        && self.city.building_at(front + out * UNDER).is_none()
                    {
                        self.put(
                            LightKind::Wall { out, arm: None },
                            at,
                            PORTICO.height,
                            &PORTICO,
                        );
                    }
                }
            }
        }
    }
}

/// The lights of the streets, the squares, the paths and the porticoes, away
/// from the lights that are `known` already.
pub(super) fn lanterns(city: &City, known: &[Light]) -> Vec<Light> {
    let nowhere = || Lit(BTreeMap::new());
    let (mut lit, mut looked_at, mut towers) = (nowhere(), nowhere(), nowhere());
    let (mut paths, mut under) = (Vec::new(), nowhere());
    for light in known {
        if !light.is_a_lamp() {
            if light.known() == Known::Seen {
                looked_at.add(light.at());
            }
        } else if city.building_at(light.at()).is_some() {
            // One under a portico leaves the street before it dark.
            under.add(light.at());
        } else if light.reach() >= TOWER_REACH {
            towers.add(light.at());
        } else {
            lit.add(light.at());
        }
    }
    let mut plan = Plan {
        city,
        lit,
        looked_at,
        towers,
        lanterns: Vec::new(),
    };
    // The squares first: there the light counts most. One of gravel is the
    // bed of a railway.
    let squares = city.areas().iter().filter(|area| {
        matches!(area.kind(), AreaKind::Square(paving) if paving != Paving::Gravel)
            && area.outline().area() >= A_SQUARE
    });
    for square in squares {
        plan.square(square);
    }
    for street in city.streets() {
        match street.kind() {
            StreetKind::Main | StreetKind::Local | StreetKind::Pedestrian => plan.street(street),
            StreetKind::Cycleway | StreetKind::Footpath => paths.push(street),
            StreetKind::Service | StreetKind::Steps => {}
        }
    }
    let in_the_green = |path: &Street| {
        let (middle, _) = path.line().point_at(path.line().length() * 0.5);
        city.areas()
            .iter()
            .any(|area| area.kind() == AreaKind::Green && area.covers(middle))
    };
    for path in paths {
        if in_the_green(path) {
            plan.path(path, &PARK);
        } else if path.kind() == StreetKind::Cycleway {
            plan.path(path, &CYCLE_PATH);
        }
    }
    // A portico is dark also where the square before it is lit.
    (plan.lit, plan.looked_at, plan.towers) = (under, nowhere(), nowhere());
    plan.porticoes();
    plan.lanterns
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    /// The nearest two lights of the open air can be.
    const NEAREST: f32 = SQUARE.apart;

    fn district() -> City {
        City::new(fixtures::district_parts()).expect("a city")
    }

    fn flood(at: Vec2, known: Known) -> Light {
        Light::new(LightSpec {
            kind: LightKind::Flood {
                towards: Vec2::X,
                rise: 60.0,
                spread: 50.0,
            },
            at,
            height: 0.1,
            colour: LAMPLIGHT,
            reach: 10.0,
            known,
        })
        .expect("a floodlight")
    }

    #[test]
    fn a_street_nobody_looked_at_has_a_lantern_on_a_wall_now_and_then() {
        let city = district();
        let lanterns = lanterns(&city, &[]);
        let (inside, open): (Vec<&Light>, Vec<&Light>) = lanterns
            .iter()
            .partition(|light| city.building_at(light.at()).is_some());
        let mut on_walls = 0;
        for lantern in &open {
            assert_eq!(lantern.known(), Known::Estimated);
            let LightKind::Wall { out, .. } = lantern.kind() else {
                // A post beside a road or in a square: not on the road, nor
                // in a house.
                assert!(city.is_free(lantern.at(), 0.2), "{lantern:?}");
                continue;
            };
            on_walls += 1;
            assert!((LOWEST..=LANTERNS.height).contains(&lantern.height()));
            // In the open, its arm long from the wall behind it.
            let behind = lantern.at() - out * (ARM + 0.2);
            assert!(city.building_at(behind).is_some(), "{lantern:?}");
        }
        assert!(on_walls > 4, "{on_walls}");
        for lamp in &inside {
            // Where one walks under a house, and a step from the open air.
            let LightKind::Wall { out, .. } = lamp.kind() else {
                panic!("{lamp:?}");
            };
            assert!(city.is_free(lamp.at(), 0.3), "{lamp:?}");
            assert!(city.building_at(lamp.at() + out * (2.0 * UNDER)).is_none());
        }
        for (row, nearest) in [(&open, NEAREST), (&inside, PORTICO.apart)] {
            for (index, one) in row.iter().enumerate() {
                for other in &row[index + 1..] {
                    assert!(one.at().distance(other.at()) >= nearest);
                }
            }
        }
    }

    #[test]
    fn a_large_square_has_rows_of_posts_unless_somebody_saw_its_floodlights() {
        let city = district();
        let square = city
            .areas()
            .iter()
            .filter(|area| matches!(area.kind(), AreaKind::Square(_)))
            .max_by(|one, other| one.outline().area().total_cmp(&other.outline().area()))
            .expect("a square");
        assert!(square.outline().area() > A_LARGE_SQUARE);
        let places = rows(square);
        assert!(places.len() > 3, "{places:?}");
        for (index, one) in places.iter().enumerate() {
            assert!(square.covers(*one));
            for other in &places[index + 1..] {
                assert!(one.distance(*other) > SQUARE.apart, "{one} {other}");
            }
        }
        let posts = |known: &[Light]| {
            let middle = square.outline().centroid();
            lanterns(&city, known)
                .iter()
                .filter(|light| {
                    light.kind() == LightKind::Post
                        && light.at().distance(middle) < LOOKED_AT_THE_SQUARE
                        && square.covers(light.at())
                })
                .count()
        };
        assert_ne!(posts(&[]), 0);
        let middle = square.outline().centroid();
        assert_eq!(posts(&[flood(middle, Known::Seen)]), 0);
        assert_eq!(posts(&[flood(middle, Known::Estimated)]), posts(&[]));
    }

    #[test]
    fn where_there_is_a_light_already_nobody_guesses_another() {
        let city = district();
        let guessed = lanterns(&city, &[]);
        let seen: Vec<Light> = guessed
            .iter()
            .map(|light| {
                Light::new(LightSpec {
                    kind: LightKind::Post,
                    at: light.at(),
                    height: light.height(),
                    colour: light.colour(),
                    reach: light.reach(),
                    known: Known::Seen,
                })
                .expect("a lamp")
            })
            .collect();
        for light in &lanterns(&city, &seen) {
            let covered = city.building_at(light.at()).is_some();
            let nearest = if covered { PORTICO.apart } else { NEAREST };
            assert!(
                seen.iter()
                    .filter(|lamp| city.building_at(lamp.at()).is_some() == covered)
                    .all(|lamp| lamp.at().distance(light.at()) >= nearest)
            );
        }
        // A floodlight is no street lamp: it keeps no lantern away.
        let flood = flood(guessed[0].at(), Known::Estimated);
        assert_eq!(lanterns(&city, &[flood]), guessed);
    }
}
