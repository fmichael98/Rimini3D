//! A bank with a quay at its foot, for the tests of whoever draws it or
//! walks on it: water to the north, a street to the south four metres above
//! the sea, between them a quay at half a metre with a wall behind it, a
//! stair up the wall, and further on a slope of grass in place of the wall.

use glam::Vec2;

use super::{Laid, Quay, QuayLine, QuaySpec};
use crate::barrier::Masonry;
use crate::city::{Area, AreaKind, CityParts, Colour, ElementId, Paving, Street, StreetKind};
use crate::fixtures;
use crate::floor::Walkway;
use crate::floor::ascent::Ascent;
use crate::matter::Matter;
use crate::shape::Polyline;
use crate::terrain::Terrain;

/// How high the water, the quay and the street are, in metres above the sea.
pub const WATER: f32 = -0.2;
/// See [`WATER`].
pub const QUAY: f32 = 0.5;
/// See [`WATER`].
pub const STREET: f32 = 4.0;
/// The middle of the foot of the stair, and where it goes up.
pub const STAIR: (Vec2, Vec2) = (Vec2::new(-30.0, -4.5), Vec2::new(-18.0, -4.5));

/// The town: level but for a rise of ten centimetres far to the west.
pub fn town() -> Terrain {
    let mut heights = vec![STREET; 21 * 13];
    for row in heights.chunks_mut(21) {
        row[0] += 0.1;
    }
    Terrain::new(Vec2::new(-100.0, -80.0), 10.0, 21, heights).unwrap_or_default()
}

/// The quay: from 40 m west to 40 m east, seven metres wide of which the
/// first is over the water; from 20 m east on, a slope behind it.
pub fn quay_spec() -> QuaySpec {
    let line = |y: f32, height: f32| QuayLine {
        places: [-40.0, -15.0, 10.0, 20.0, 40.0]
            .map(|x| Vec2::new(x, y))
            .to_vec(),
        heights: vec![height; 5],
    };
    let brink = [
        (-40.0, -6.0),
        (-15.0, -6.0),
        (10.0, -6.0),
        (20.0, -12.0),
        (40.0, -12.0),
    ];
    QuaySpec {
        id: ElementId(1),
        lines: vec![line(1.0, QUAY), line(-6.0, QUAY)],
        front: None,
        brink: Some(brink.map(|(x, y)| Vec2::new(x, y)).to_vec()),
        strips: vec![
            Laid::Paved(Paving::Sett, Some(Colour([150, 140, 134]))),
            Laid::Grass,
        ],
        along: None,
        wall: (Masonry::Brick, None),
        ends: None,
        growth: 0.0,
        afloat: false,
    }
}

/// The bank with its quay, a stair of twenty steps and the street above.
pub fn quayside_parts() -> CityParts {
    let mut parts = fixtures::district_parts();
    parts.buildings.clear();
    parts.barriers.clear();
    parts.shrubs.clear();
    parts.props.clear();
    parts.places.clear();
    parts.monuments.clear();
    parts.marks.clear();
    parts.inlays.clear();
    parts.beds.clear();
    let ring = [(-60.0, 0.0), (60.0, 0.0), (60.0, 30.0), (-60.0, 30.0)];
    let water = Area::new(
        ElementId(2),
        AreaKind::Water,
        ring.map(|(x, y)| Vec2::new(x, y)).to_vec(),
        Vec::new(),
        None,
    );
    parts.areas = water
        .map(|water| water.with_level(WATER))
        .into_iter()
        .collect();
    let street = Street::new(
        ElementId(3),
        vec![Vec2::new(-60.0, -20.0), Vec2::new(60.0, -20.0)],
        StreetKind::Pedestrian,
        Some(4.0),
        Some(Paving::Slabs),
        None,
        false,
    );
    parts.streets = street.into_iter().collect();
    let town = town();
    let quay = Quay::new(&quay_spec(), &town);
    parts.terrain = town.with_quays(quay.into_iter().collect());
    let up = [STAIR.0, STAIR.1, STAIR.1 - Vec2::new(0.0, 5.0)];
    let stair = Polyline::new(up).ok().and_then(|line| {
        let stair = Ascent {
            line: &line,
            width: 1.8,
            count: Some(20),
            gap: 0.0,
            matter: Matter::Paving,
            tone: Colour([206, 201, 190]),
        };
        Walkway::climbing(&stair, &|at| parts.terrain.height_at(at)).ok()
    });
    parts.walkways = stair.into_iter().collect();
    parts
}
