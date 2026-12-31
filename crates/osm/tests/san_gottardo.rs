//! Viale San Gottardo, from the park of the 25th of April to viale 23
//! Settembre: what was measured on it from the air is in the city, and one
//! walks it from end to end.
//!
//! Places are given as they were measured, in the straight frame of the
//! street: metres from its end at the park, and metres to the left of who
//! walks away from it.

use std::path::Path;

use glam::Vec2;
use rimini_domain::city::{Building, City, Paving, RoofShape};
use rimini_domain::geo::LatLon;
use rimini_domain::on_roof::OnRoofKind;
use rimini_domain::strip::Beside;
use rimini_domain::walk::BODY_RADIUS;

/// A place of the street on the plan of the city. It was measured in metres
/// from the middle of the map by a plain rule (so many metres a degree), which
/// a kilometre away is a metre and a half off the plan of the game: it goes
/// through latitude and longitude, as what is written of the street does.
fn at(city: &City, along: f32, left: f32) -> Vec2 {
    const DEGREE: (f64, f64) = (79_994.7, 110_950.0);
    // Where the map has the end of the street, the way it runs, and how far
    // the drawing of the map lies from the survey.
    let (end, way, drawing) = (
        Vec2::new(-873.3, 408.0),
        Vec2::new(0.346_36, 0.938_1),
        Vec2::new(0.85, -0.7),
    );
    let metres = end + way * along + Vec2::new(-way.y, way.x) * left + drawing;
    let place = LatLon::new(
        44.060_799_8 + f64::from(metres.y) / DEGREE.1,
        12.567_614_6 + f64::from(metres.x) / DEGREE.0,
    );
    place.map_or(Vec2::NAN, |place| city.projection().to_plan(place))
}

fn rimini() -> Result<rimini_osm::Import, rimini_osm::ImportError> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/osm/centro-storico.osm.json.gz");
    rimini_osm::read_file(&path)
}

/// The building that stands on a place, if there is one.
fn standing(city: &City, place: Vec2) -> Option<&Building> {
    city.buildings()
        .iter()
        .find(|building| building.covers(place))
}

/// Whether one can stand every half metre on the way from place to place.
fn walked(city: &City, way: &[(f32, f32)]) {
    for leg in way.windows(2) {
        let (from, to) = (at(city, leg[0].0, leg[0].1), at(city, leg[1].0, leg[1].1));
        let steps = (from.distance(to) / 0.5).ceil().max(1.0);
        for step in 0..=steps as usize {
            let here = from.lerp(to, step as f32 / steps);
            assert!(
                city.is_free(here, BODY_RADIUS),
                "{leg:?}: stopped at {here}"
            );
        }
    }
}

#[test]
fn viale_san_gottardo_is_as_it_was_measured_from_the_air() {
    let import = rimini().expect("the snapshot is read");
    let city = &import.city;

    // Asphalt from wall to wall, its middle where the survey has it: the map
    // drew it along the wall on one side.
    let stretches: Vec<_> = city
        .streets()
        .iter()
        .filter(|street| street.name() == Some("Viale San Gottardo"))
        .collect();
    assert_eq!(stretches.len(), 3);
    for stretch in &stretches {
        assert_eq!(stretch.paving(), Paving::Asphalt);
        assert_eq!(
            stretch.beside().and_then(Beside::rest),
            Some(Paving::Asphalt)
        );
    }
    walked(
        city,
        &[
            (-4.0, 3.9),
            (64.0, 3.9),
            (132.0, 3.1),
            (181.0, 2.2),
            (282.0, 0.7),
        ],
    );

    // Number 32: five floors, and set back on top of them a sixth that is
    // the shape of its own, with the terrace all around it.
    let palace = standing(city, at(city, -1.2, -8.0)).expect("number 32");
    let lot = palace.lot().expect("the house somebody described");
    assert!((lot.width() - 23.2).abs() < 0.5, "{}", lot.width());
    assert_eq!(palace.roof(), Some(RoofShape::Flat));
    let above = standing(city, at(city, 8.0, -10.0)).expect("its top floor");
    assert_ne!(above.id(), palace.id());
    assert!((above.outline().area() - 209.0).abs() < 3.0);
    // The head of the stair is a body of its own, higher than what it is on.
    let stair = standing(city, at(city, 12.0, -18.0)).expect("the stair");
    assert!(stair.id() != above.id() && (stair.outline().area() - 19.5).abs() < 1.0);
    assert!(stair.eaves() > above.eaves() + 1.5);
    for terrace in [(-1.0, -6.0), (19.0, -10.0), (14.0, -28.0), (4.0, -16.5)] {
        let under = standing(city, at(city, terrace.0, terrace.1)).map(Building::id);
        assert_eq!(under, Some(palace.id()), "{terrace:?}");
    }
    // One goes around it from the street to the park, and to the next road
    // over the grass: only what is drawn stops.
    walked(
        city,
        &[(-3.6, 3.0), (-3.7, -13.0), (6.0, -29.5), (9.0, -34.0)],
    );
    walked(city, &[(-3.7, -13.0), (-8.0, -17.6), (-20.0, -2.5)]);
    assert!(
        !city.is_free(at(city, 10.6, -38.5), BODY_RADIUS),
        "the fence"
    );
}

#[test]
fn the_lots_of_viale_san_gottardo_have_walls_that_stop_and_ways_in_that_do_not() {
    let import = rimini().expect("the snapshot is read");
    let city = &import.city;

    // The low wall of number 27 stops who walks into it, and its ways in
    // are open: the one for people, and the one for cars at its side.
    for (place, free) in [
        ((52.0, 8.3), false),
        ((58.0, 8.2), false),
        ((54.4, 8.3), true),
        ((61.4, 8.1), true),
    ] {
        assert_eq!(
            city.is_free(at(city, place.0, place.1), BODY_RADIUS),
            free,
            "{place:?}"
        );
    }
    walked(city, &[(54.4, 5.0), (54.4, 11.0)]);
    // The railing of number 24, and the way in beside the corner.
    assert!(!city.is_free(at(city, 70.0, -0.2), BODY_RADIUS));
    walked(city, &[(79.1, 2.5), (79.1, -2.5)]);
    // Nothing between the street and the houses at 8, 6 and 4 but a lamp.
    walked(city, &[(208.0, 1.5), (208.0, -3.5), (230.0, -3.5)]);

    assert!(
        !city.is_free(at(city, 218.5, -4.4), BODY_RADIUS),
        "the lamp"
    );

    // The map drew the houses from 10 to 4 as one: they are five, with an
    // open way 4.7 m wide between number 10 and number 8.
    let houses = [
        (189.0, -12.0),
        (206.0, -12.0),
        (215.0, -12.0),
        (228.0, -12.0),
        (186.0, -28.0),
    ]
    .map(|(along, left)| standing(city, at(city, along, left)).map(Building::id));
    for (index, house) in houses.iter().enumerate() {
        assert!(
            house.is_some() && !houses[..index].contains(house),
            "{houses:?}"
        );
    }
    walked(city, &[(198.4, 1.5), (198.4, -16.0)]);

    // The solar panels seen on five of the roofs.
    let panels = city
        .buildings()
        .iter()
        .filter(|building| {
            building
                .on_roof()
                .iter()
                .any(|thing| thing.kind() == OnRoofKind::Panels)
        })
        .count();
    assert!(panels >= 4, "{panels}");
}
