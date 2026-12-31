//! The streets of stone: their carriageway, the strips beside it, and what
//! goes on from there to the houses.
//!
//! A carriageway is laid with its strips, one street after the other, so
//! that the bands of an important street run on across the mouths of the
//! lanes beside it. What reaches the houses comes at the very end, after
//! everything with a shape of its own: it takes only what would be left to
//! nobody.

use std::collections::HashMap;

use glam::Vec2;
use rimini_domain::city::{BuildingKind, City, Paving, Street, StreetKind};
use rimini_domain::shape::Aabb;
use rimini_domain::strip::{Beside, MOST, Make, Strip};
use rimini_materials::chevron::{ACROSS, ACROSS_PERIOD};

use super::run::{Run, Sides};
use super::{
    BOARDS, BRICKS, CAST, CUBES, Grains, KERB_STONE, Laying, SAWN, STONE, Skin, TWO_TONE, arcs,
    bar, by_importance, drawn_with, shaded, slabs, toned,
};
use crate::mesh::{Surface, Tint};
use crate::plan::{Region, band, difference, grown, region_of};

/// How far beyond its edge a street of the old town is paved, in metres: to
/// the foot of the houses. Where somebody measured what lies beside it, from
/// the last strip, and a little further: he saw it reach the walls.
const TO_THE_HOUSES: (f32, f32) = (3.5, 5.0);
/// How far from the last strip of a measured street its pavement surely
/// goes, in metres, whatever else is near.
const A_PAVEMENT: f32 = 1.9;
/// How far inside the walls of a house nothing is laid, in metres: the
/// paving goes this far under them, as deep as a door sits in its wall.
const INSIDE_THE_WALLS: f32 = 0.32;
/// Two streets whose ends are closer than this, in metres, are one after
/// the other.
const SAME_PLACE: f32 = 0.5;
/// A road runs straight on past a corner if two of its ways there are at
/// least this far apart (the cosine of the angle between them: 120 degrees).
const STRAIGHT_ON: f32 = -0.5;

/// The surface a stone paving is laid in; nothing for what is not stone.
pub(super) fn stone_surface(paving: Paving) -> Option<Surface> {
    STONE
        .iter()
        .find(|(known, _)| *known == paving)
        .map(|(_, surface)| *surface)
}

/// Whether a road has asphalt from wall to wall, without a pavement: where
/// somebody looked and saw no kerb at its sides.
pub(super) fn reaches_the_walls(street: &Street) -> bool {
    street.is_carriageway()
        && street
            .beside()
            .is_some_and(|beside| beside.rest() == Some(Paving::Asphalt))
}

/// The tint a paving is laid with where nobody saw its colour: stones as
/// they are photographed or painted, boards in the grey of old timber.
pub(super) fn plain(surface: Surface) -> Tint {
    match surface {
        Surface::Wood => BOARDS,
        Surface::Kerb => KERB_STONE.1,
        Surface::Cubes => CUBES,
        Surface::SawnSlabs => SAWN,
        Surface::Concrete => CAST,
        Surface::PaleBrick => BRICKS,
        Surface::SplitSlabs => slabs::SANDSTONE,
        Surface::TwoToneCubes => TWO_TONE,
        _ => [1.0, 1.0, 1.0, 1.0],
    }
}

/// How the stones of a street run: along its middle line, stretch by
/// stretch, for what is laid out from it (the points of the herringbone, the
/// strips beside it, the boards of a boardwalk), found out to `reach` metres; by the
/// compass of the whole street for the rest.
fn run_of(
    street: &Street,
    surface: Surface,
    straight: Vec2,
    reach: f32,
) -> Box<dyn Fn(Vec2) -> Run> {
    let compass = Run::by_the_compass(straight);
    let follows = matches!(
        surface,
        Surface::Flagstone
            | Surface::Chevron
            | Surface::SawnSlabs
            | Surface::Cubes
            | Surface::TwoToneCubes
            | Surface::Kerb
            | Surface::Wood
    );
    if !follows {
        return Box::new(move |_| compass);
    }
    let middle = Sides::along(street.line().points(), reach);
    Box::new(move |at| middle.nearest(at).unwrap_or(compass))
}

/// What a strip is laid in.
fn made_of(strip: Strip) -> Option<(Surface, Tint)> {
    match strip.make() {
        Make::Course(stone) => Some(drawn_with(stone)),
        Make::Paved(paving) => stone_surface(paving).map(|surface| (surface, plain(surface))),
    }
}

/// One paving of a street, out to `reach` metres from its middle line on
/// both sides, without what lies `beyond` its ends: what of it is still free.
fn lay(
    city: &City,
    (street, grains): (&Street, &Grains),
    (surface, tint): (Surface, Tint),
    (reach, beyond): (f32, &[Region]),
    skin: &mut Skin,
) {
    let laying = Laying {
        height: 0.0,
        surface,
        tint: shaded(tint, street.name(), street.id().0),
        grain: grains.along(street),
        walked: true,
    };
    let mut bed = band(street.line().points(), reach * 2.0);
    if !beyond.is_empty() {
        bed = difference(&bed, beyond);
    }
    if surface == Surface::Porphyry {
        arcs::pave(city, &bed, laying, skin);
        return;
    }
    let run = run_of(street, surface, laying.grain, reach);
    skin.claim_along(&bed, laying, run.as_ref());
}

/// The ground the houses along a street stand on, as far as `reach` metres
/// from its middle line, a hand inside their walls: nobody sees what is laid
/// there.
fn under_the_houses(city: &City, street: &Street, reach: f32) -> Vec<Region> {
    let Some(along) = Aabb::around(street.line().points().iter().copied()) else {
        return Vec::new();
    };
    let near = along.grown(reach);
    let houses: Vec<Region> = city
        .buildings()
        .iter()
        .filter(|house| house.base() < 0.1 && house.kind() != BuildingKind::Canopy)
        .filter(|house| house.outline().bounds().overlaps(&near))
        .filter(|house| {
            house
                .seen()
                .is_none_or(|(_, seen)| seen.portico().is_none())
        })
        .filter(|house| house.front().is_none() && house.loggia().is_none())
        .map(|house| region_of(house.outline(), house.courtyards()))
        .collect();
    grown(&houses, -INSIDE_THE_WALLS)
}

/// The small blocks of the lanes of the Borgo beside their chevron, in rows
/// across the street, from `inner` to `outer` metres from its middle line. The
/// picture has them in a strip as wide as they repeat: they are laid strip by
/// strip, each from there.
fn lay_across(
    city: &City,
    (street, grains): (&Street, &Grains),
    tint: Tint,
    (inner, outer): (f32, f32),
    beyond: &[Region],
    skin: &mut Skin,
) {
    let laying = Laying {
        height: 0.0,
        surface: Surface::Chevron,
        tint: shaded(tint, street.name(), street.id().0),
        grain: grains.along(street),
        walked: true,
    };
    let compass = Run::by_the_compass(laying.grain);
    let middle = Sides::along(street.line().points(), outer);
    let mut beyond = beyond.to_vec();
    beyond.extend(under_the_houses(city, street, outer));
    let mut from = inner;
    while from < outer - 1e-3 {
        let to = (from + ACROSS_PERIOD).min(outer);
        let mut bed = band(street.line().points(), to * 2.0);
        if !beyond.is_empty() {
            bed = difference(&bed, &beyond);
        }
        let run = |at: Vec2| {
            let along = middle.nearest(at).unwrap_or(compass);
            along.moved_out(at, from, ACROSS)
        };
        skin.claim_along(&bed, laying, &run);
        from = to;
    }
}

/// What of a circle round each end of a street lies beyond that end, where
/// no other street with the same strips goes on from there. A band is round
/// at its ends, which is right at a bend between two stretches of the same
/// street; at the last of them the strips stop, they do not turn round it.
fn beyond_the_ends(street: &Street, streets: &[&Street], reach: f32) -> Vec<Region> {
    let line = street.line().points();
    let ends = [line.first().zip(line.get(1)), {
        let mut back = line.iter().rev();
        back.next().zip(back.next())
    }];
    let goes_on = |end: Vec2| {
        streets.iter().any(|other| {
            other.id() != street.id()
                && other.beside() == street.beside()
                && [other.line().points().first(), other.line().points().last()]
                    .into_iter()
                    .flatten()
                    .any(|its| its.distance(end) < SAME_PLACE)
        })
    };
    ends.into_iter()
        .flatten()
        .filter(|(end, _)| !goes_on(**end))
        .filter_map(|(end, before)| {
            let out = (*end - *before).try_normalize()?;
            // A little less at the sides than all of it: no hair is left.
            let half = reach * 0.5 + 0.1;
            Some(bar(*end + out * half, out, half, reach + 0.1))
        })
        .collect()
}

/// The asphalt roads by the corners of their lines, each with the ways it
/// goes on from there: to see where a street ends on a road.
struct Roads<'a>(HashMap<(i32, i32), Vec<(&'a Street, Vec2)>>);

impl<'a> Roads<'a> {
    fn key(at: Vec2) -> (i32, i32) {
        let near = (at / SAME_PLACE).round();
        (near.x as i32, near.y as i32)
    }

    fn of(city: &'a City) -> Self {
        let mut corners: HashMap<_, Vec<_>> = HashMap::new();
        for road in city.streets().iter().filter(|road| road.is_carriageway()) {
            let line = road.line().points();
            for (index, corner) in line.iter().enumerate() {
                let near = [index.checked_sub(1), Some(index + 1)];
                let ways = near.into_iter().flatten().filter_map(|other| {
                    let way = (*line.get(other)? - *corner).try_normalize()?;
                    Some((road, way))
                });
                corners.entry(Self::key(*corner)).or_default().extend(ways);
            }
        }
        Self(corners)
    }

    /// The beds of the roads that run on past an end of a street: two ways
    /// lead on from there, one the other way of the other. The street stops
    /// at their edge; where a road only ends at it, one is paved to the end.
    fn crossing(&self, street: &Street) -> Vec<Region> {
        let line = street.line().points();
        let mut beds = Vec::new();
        for end in [line.first(), line.last()].into_iter().flatten() {
            let Some(ways) = self.0.get(&Self::key(*end)) else {
                continue;
            };
            let runs_on = |(_, one): &(&Street, Vec2)| {
                ways.iter().any(|(_, other)| one.dot(*other) < STRAIGHT_ON)
            };
            for (road, _) in ways.iter().filter(|way| runs_on(way)) {
                beds.extend(band(road.line().points(), road.width()));
            }
        }
        beds
    }
}

/// The carriageways of stone with the strips beside them: the larger stones
/// first, then the more important streets. All the carriageways of a stone
/// come before their strips, which would else cross the next stretch of
/// their own street where the two meet.
pub(super) fn carriageways(city: &City, grains: &Grains, skin: &mut Skin) {
    let roads = Roads::of(city);
    for (paving, surface) in STONE {
        let streets = by_importance(
            city.streets()
                .iter()
                .filter(|street| street.paving() == paving),
        );
        for street in &streets {
            // The colour it was seen in from the air, if anybody looked.
            let tint = street
                .tone()
                .map_or_else(|| plain(surface), |tone| toned(surface, tone));
            let half = street.width() * 0.5;
            let roads = roads.crossing(street);
            lay(
                city,
                (street, grains),
                (surface, tint),
                (half, &roads),
                skin,
            );
        }
        for turn in 0..MOST {
            for street in &streets {
                let strip = street.beside().and_then(|beside| beside.strips().nth(turn));
                let Some((made, end)) = strip.and_then(|(strip, end)| Some((made_of(strip)?, end)))
                else {
                    continue;
                };
                let reach = street.width() * 0.5 + end;
                let mut beyond = beyond_the_ends(street, &streets, reach);
                beyond.extend(roads.crossing(street));
                if made.0 == Surface::Chevron {
                    let inner = reach - strip.map_or(0.0, |(strip, _)| strip.width());
                    lay_across(
                        city,
                        (street, grains),
                        made.1,
                        (inner, reach),
                        &beyond,
                        skin,
                    );
                    continue;
                }
                lay(city, (street, grains), made, (reach, &beyond), skin);
            }
        }
    }
}

/// What lies beside the streets where people and carts go, from the last
/// strip of each to the houses: the paving somebody saw there, or else the
/// stone of the street itself, which in the old town runs from wall to wall.
pub(super) fn out_to_the_houses(city: &City, grains: &Grains, skin: &mut Skin) {
    let streets = city.streets().iter().filter(|street| {
        street.paving().is_stone()
            && matches!(
                street.kind(),
                StreetKind::Main | StreetKind::Local | StreetKind::Pedestrian
            )
    });
    for street in by_importance(streets) {
        let beyond = if street.beside().is_some() {
            TO_THE_HOUSES.1
        } else {
            TO_THE_HOUSES.0
        };
        rest(city, (street, grains), beyond, skin);
    }
}

/// The first steps of what somebody measured beside a street, before the
/// pavements nobody measured: at a corner, the slabs of the main street run
/// on to its walls and the pavement of the lane begins there.
pub(super) fn measured_sides(city: &City, grains: &Grains, skin: &mut Skin) {
    let streets = city.streets().iter().filter(|street| {
        street.paving().is_stone() && street.beside().is_some_and(|beside| beside.reach() > 0.0)
    });
    for street in by_importance(streets) {
        rest(city, (street, grains), A_PAVEMENT, skin);
    }
}

/// What goes on from the last strip of a street, for `beyond` metres.
fn rest(city: &City, (street, grains): (&Street, &Grains), beyond: f32, skin: &mut Skin) {
    let seen = street.beside();
    let paving = seen.and_then(Beside::rest);
    let Some(surface) = stone_surface(paving.unwrap_or(street.paving())) else {
        return;
    };
    // Its own colour, or that of the street if it is the same stone.
    let tone = match paving {
        Some(_) => seen.and_then(Beside::tone),
        None => street.tone(),
    };
    let tint = tone.map_or_else(|| plain(surface), |tone| toned(surface, tone));
    let inner = street.width() * 0.5 + seen.map_or(0.0, Beside::reach);
    let reach = inner + beyond;
    if surface == Surface::Chevron {
        lay_across(city, (street, grains), tint, (inner, reach), &[], skin);
        return;
    }
    lay(city, (street, grains), (surface, tint), (reach, &[]), skin);
}
