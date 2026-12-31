//! The real city, whole: what stands in it touches the ground, and by night
//! no part of the ground is burnt.

use std::path::Path;
use std::sync::LazyLock;

use glam::Vec2;
use rimini_domain::city::City;

/// Rimini as the repository keeps it, read once for the tests of this file.
#[expect(
    clippy::expect_used,
    reason = "a test that cannot read the map has nothing to say"
)]
fn rimini() -> &'static City {
    static RIMINI: LazyLock<City> = LazyLock::new(|| {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/osm/centro-storico.osm.json.gz");
        rimini_osm::read_file(&path)
            .expect("the snapshot is read")
            .city
    });
    &RIMINI
}

/// Street lamps make pools of light with dimmer ground between them. When
/// piazza Tre Martiri got its real lamps, two on every post and a post every
/// eighteen metres, their light added up to one white floor of 2100 m²: over
/// it no paving could be told from another.
#[test]
fn by_night_the_lamps_make_pools_and_not_a_white_floor() {
    use rimini_domain::light::of_the_town;
    use rimini_worldgen::lamplight::{MOST_ON_THE_GROUND, SQUARE, lamplight};

    /// So much light on pale paving is the brightest ground of the
    /// photographs of the town by night (sRGB 196 176 124).
    const BRIGHT: f32 = 0.25;
    /// The largest pool there may be, in m²: a square lit by four posts.
    const POOL: f32 = 400.0;

    let city = rimini();
    let light = lamplight(city, &of_the_town(city));
    let middle = |square: usize| {
        let (column, row) = (square % light.columns, square / light.columns);
        light.origin + Vec2::new(column as f32 + 0.5, row as f32 + 0.5) * SQUARE
    };
    let given: Vec<f32> = (0..light.texels.len())
        .map(|square| light.on_the_ground(middle(square), city.ground(middle(square))))
        .collect();
    let most = given.iter().copied().fold(0.0, f32::max);
    assert!(
        most > BRIGHT && most <= MOST_ON_THE_GROUND + 0.02,
        "{most} somewhere"
    );
    // Pool after pool: from a bright square to its bright neighbours.
    let mut left: Vec<bool> = given.iter().map(|light| *light > BRIGHT).collect();
    let mut pools = 0;
    while let Some(first) = left.iter().position(|bright| *bright) {
        left[first] = false;
        let (mut found, mut at) = (vec![first], 0);
        while let Some(&square) = found.get(at) {
            at += 1;
            let column = square % light.columns;
            let beside = [
                (column > 0).then(|| square - 1),
                (column + 1 < light.columns).then_some(square + 1),
                square.checked_sub(light.columns),
                Some(square + light.columns),
            ];
            for near in beside.into_iter().flatten() {
                if left.get(near).copied().unwrap_or(false) {
                    left[near] = false;
                    found.push(near);
                }
            }
        }
        let area = found.len() as f32 * SQUARE * SQUARE;
        let place = middle(first);
        assert!(area <= POOL, "{area} m² of burnt ground near {place}");
        pools += 1;
    }
    assert!(pools > 1000, "{pools}");
}

#[test]
fn everything_stands_on_the_ground_in_the_centres_and_every_wall_is_there() {
    use rimini_domain::shape::Aabb;
    use rimini_worldgen::audit::rests::{Rest, check};
    use rimini_worldgen::audit::walls;

    let city = rimini();
    let world = rimini_worldgen::build(city);
    // Piazza Cavour, piazza Tre Martiri, the Arch, the head of the bridge,
    // the station.
    for (name, at) in [
        ("Cavour", Vec2::new(-135.0, -12.0)),
        ("Tre Martiri", Vec2::new(70.0, -170.0)),
        ("Arco", Vec2::new(240.0, -420.0)),
        ("ponte", Vec2::new(-300.0, 270.0)),
        ("stazione", Vec2::new(501.0, 348.0)),
    ] {
        let around = Aabb { min: at, max: at }.grown(90.0);
        let found = check(city, &world, Some(around));
        assert!(found.looked.0 > 1000, "{name}: {:?}", found.looked);
        let hangs: Vec<_> = found
            .loose
            .iter()
            .filter(|one| one.rest != Rest::Sunk)
            .collect();
        assert!(hangs.is_empty(), "{name}: {hangs:#?}");
    }
    // Of the walls, those of the whole town: none is missing anywhere.
    let found = walls::check(city, &world, None);
    assert!(found.looked > 1_000_000, "{}", found.looked);
    assert_eq!(found.holes, []);
}
