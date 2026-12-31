//! The snapshot of Rimini kept in the repository is understood: what a
//! person who knows the town expects to find is there.

use std::path::Path;
use std::sync::LazyLock;

use glam::Vec2;
use rimini_domain::barrier::Masonry;
use rimini_domain::blockwork::Blockwork;
use rimini_domain::city::{
    Area, AreaKind, Building, BuildingKind, City, Colour, HEADROOM, HeightSource, Monument,
    PlaceKind, PropKind, RoofShape, WallFinish,
};
use rimini_domain::front::{ArcadeFront, Filling};
use rimini_domain::geo::LatLon;
use rimini_domain::inlay::{Inlay, Stone};
use rimini_domain::playhouse::{Above, Bay, Ground};
use rimini_domain::shape::Aabb;
use rimini_domain::standing::level;
use rimini_domain::tone::Tone;
use rimini_domain::walk::BODY_RADIUS;
use rimini_osm::Import;

/// Rimini as the repository keeps it, read once for all the tests of this
/// file: laying the whole town takes many seconds, and nobody changes it.
#[expect(
    clippy::expect_used,
    reason = "a test that cannot read the map has nothing to say"
)]
fn rimini() -> &'static Import {
    static RIMINI: LazyLock<Import> = LazyLock::new(|| {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/osm/centro-storico.osm.json.gz");
        rimini_osm::read_file(&path).expect("the snapshot is read")
    });
    &RIMINI
}

/// Whether a building begins on the roof of another (a wall set back behind
/// a terrace), and not over a passage.
fn stands_on_another(city: &City, building: &Building) -> bool {
    let place = building.outline().interior_point();
    let here = Aabb {
        min: place,
        max: place,
    };
    city.buildings_in(here)
        .iter()
        .any(|under| under.covers(place) && under.base() < building.base())
}

#[test]
fn the_snapshot_of_rimini_becomes_the_city() {
    let import = rimini();
    let city = &import.city;

    assert_eq!(city.name(), "Rimini");
    let origin = city.projection().origin();
    assert!(
        (origin.lat() - 44.061).abs() < 0.01 && (origin.lon() - 12.568).abs() < 0.01,
        "{origin:?}"
    );
    let size = city.bounds().size();
    assert!(
        size.x > 1500.0 && size.x < 2600.0 && size.y > 1400.0 && size.y < 2400.0,
        "{size}"
    );
    assert!(
        city.buildings().len() > 1800,
        "{} buildings",
        city.buildings().len()
    );
    assert!(
        city.streets().len() > 1000,
        "{} streets",
        city.streets().len()
    );
    assert!(city.props().len() > 500, "{} things", city.props().len());
    // Nearly everything is used; what is not is explained.
    assert!(import.report.left_out_count() < 100, "{}", import.report);

    let place = |name: &str| {
        city.places()
            .iter()
            .find(|place| place.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
    };
    for square in ["Piazza Cavour", "Piazza Tre Martiri", "Piazza Malatesta"] {
        let place = place(square);
        assert_eq!(place.kind, PlaceKind::Square, "{square}");
        // One can stand there.
        let standing = city.free_point_near(place.at, BODY_RADIUS);
        assert!(
            city.is_free(standing, BODY_RADIUS) && standing.distance(place.at) < 30.0,
            "{square}"
        );
    }
    for sight in [
        "Ponte di Tiberio",
        "Arco d'Augusto",
        "Tempio Malatestiano",
        "Castel Sismondo",
        "Teatro Amintore Galli",
    ] {
        place(sight);
    }
    // The first place of the list is where one arrives: a square.
    assert_eq!(city.places()[0].kind, PlaceKind::Square);

    let bridge = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Bridge(bridge) if bridge.name() == Some("Ponte di Tiberio") => Some(bridge),
            _ => None,
        })
        .expect("the bridge of Tiberius");
    // Five arches over some seventy metres, as it has stood for two thousand years.
    assert_eq!(bridge.arches(), 5);
    let length = bridge.from().distance(bridge.to());
    assert!((60.0..80.0).contains(&length), "{length} m");
    assert!(
        (6.0..11.0).contains(&bridge.width()),
        "{} m wide",
        bridge.width()
    );
    assert!(
        city.monuments().iter().any(|monument| matches!(monument, Monument::Arch(arch) if arch.name() == Some("Arco d'Augusto"))),
        "the arch of Augustus"
    );

    // Told work by work: no block of the map is left where it stands.
    let castle = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Castle(castle) if castle.name() == Some("Castel Sismondo") => Some(castle),
            _ => None,
        })
        .expect("the castle");
    assert!(city.building_at(castle.centre()).is_none());
    let temple = city
        .buildings()
        .iter()
        .find(|building| building.name() == Some("Tempio Malatestiano"))
        .expect("the temple");
    assert_eq!(temple.kind(), BuildingKind::Church);
    // The harbour canal is water, and the bridge crosses it.
    let middle = (bridge.from() + bridge.to()) * 0.5;
    assert!(!city.is_water(middle), "one walks on the bridge");
}

#[test]
fn what_the_region_measured_from_the_air_is_in_the_city() {
    let import = rimini();
    let city = &import.city;

    // Nearly every building has its height, and the blocks of the old town
    // are cut into the bodies they are made of. (They were counted in the
    // thousands when every body came in strips: these are the bodies.)
    let report = &import.report;
    assert!(report.measured > 1800, "{report}");
    assert!(
        report.split.0 > 300 && report.split.1 > report.split.0 * 3,
        "{report}"
    );
    let measured = city
        .buildings()
        .iter()
        .filter(|building| building.height_source() == HeightSource::Measured)
        .count();
    assert!(
        measured * 10 > city.buildings().len() * 9,
        "{measured} measured of {}",
        city.buildings().len()
    );
    // No two buildings share an id, bodies included.
    let mut ids: Vec<_> = city.buildings().iter().map(Building::id).collect();
    ids.sort_unstable();
    let twice: Vec<_> = ids
        .windows(2)
        .filter(|pair| pair[0] == pair[1])
        .map(|pair| (pair[0].source(), pair[0].number()))
        .collect();
    assert!(twice.is_empty(), "{twice:?}");
    // The tower by the station stands a hundred metres over everything else.
    let tallest = city
        .buildings()
        .iter()
        .map(Building::eaves)
        .fold(0.0_f32, f32::max);
    assert!((80.0..115.0).contains(&tallest), "{tallest} m");

    // Nearly every roof has the colour the picture from the air shows: most
    // are tiles, redder than blue, and where no tiles show a house has a
    // terrace.
    let (tiles, other) = report.roofs_seen;
    assert!(
        tiles + other > 3400 && tiles > other * 2 && other > 800,
        "{report}"
    );
    let seen: Vec<_> = city
        .buildings()
        .iter()
        .filter_map(|building| Some((building.roof_colour()?.0, building.roof())))
        .collect();
    assert!(
        seen.len() * 20 > city.buildings().len() * 19,
        "{} roofs seen",
        seen.len()
    );
    let red = |colour: [u8; 3]| u32::from(colour[0]) * 9 >= u32::from(colour[2]) * 10;
    let flat = |roof| roof == Some(RoofShape::Flat);
    let red_and_pitched = seen
        .iter()
        .filter(|(colour, roof)| red(*colour) && !flat(*roof));
    assert!(red_and_pitched.count() * 5 > seen.len() * 3);
    let grey_houses_with_a_pitch = city.buildings().iter().filter(|building| {
        matches!(building.kind(), BuildingKind::House | BuildingKind::Civic)
            && building.roof().is_none()
            && building.roof_colour().is_some_and(|colour| !red(colour.0))
    });
    // (A handful at most: the middle of the reds of a roof can be a shade off red.)
    assert!(grey_houses_with_a_pitch.count() < 6);
}

#[test]
fn the_ground_the_water_and_the_passages_of_rimini_are_the_real_ones() {
    let import = rimini();
    let (city, report) = (&import.city, &import.report);

    // The ground is the one the Region surveyed: from the level of the sea
    // to some ten metres above it.
    let (lowest, highest) = report.ground.expect("the ground was measured");
    assert!(
        (-10..=5).contains(&lowest) && (80..=120).contains(&highest),
        "{report}"
    );
    assert!(!city.terrain().is_flat());
    let place = |name: &str| {
        city.places()
            .iter()
            .find(|place| place.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
            .at
    };
    // The old town stands on a rise; the park in the old bed of the river
    // is metres below it.
    let (square, park) = (
        city.ground(place("Piazza Tre Martiri")),
        city.ground(place("Parco 25 Aprile")),
    );
    assert!((3.0..6.0).contains(&square), "the square at {square} m");
    assert!((0.0..2.0).contains(&park), "the park at {park} m");
    // The water of the canal is at the level of the sea, and where the old
    // bridge crosses it the ground goes on at the height of the banks.
    let canal = city
        .areas()
        .iter()
        .filter(|area| area.kind() == AreaKind::Water)
        .max_by(|a, b| a.outline().area().total_cmp(&b.outline().area()))
        .expect("water");
    let level = canal.level().expect("the level of the canal was measured");
    assert!((-0.8..0.4).contains(&level), "the canal at {level} m");
    let bridge = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Bridge(bridge) => Some(bridge),
            _ => None,
        })
        .expect("the bridge");
    let middle = (bridge.from() + bridge.to()) * 0.5;
    let over_the_water = city.ground(middle) - level;
    assert!(over_the_water > 3.0, "{over_the_water} m over the water");

    // The lanes that go through buildings are open: over each there is a
    // room that begins above the heads, and under it one stands.
    assert!(report.opened >= 20, "{report}");
    let rooms: Vec<&Building> = city
        .buildings()
        .iter()
        .filter(|building| building.base() > HEADROOM && !stands_on_another(city, building))
        .collect();
    // Not in the place of the pier that carries it, where the room is so
    // small (the corner of a portico) that its middle is there.
    let carried = |place: Vec2| {
        city.props()
            .iter()
            .any(|prop| matches!(prop.kind, PropKind::Pillar(_)) && prop.at.distance(place) < 0.7)
    };
    let rooms: Vec<&Building> = rooms
        .into_iter()
        .filter(|room| !carried(room.outline().interior_point()))
        .collect();
    let walkable = rooms
        .iter()
        .filter(|room| city.is_free(room.outline().interior_point(), BODY_RADIUS))
        .count();
    assert!(
        rooms.len() >= 20 && walkable * 10 >= rooms.len() * 9,
        "{walkable} of {}",
        rooms.len()
    );
}

#[test]
fn the_square_of_the_three_martyrs_has_the_design_of_its_paving() {
    let import = rimini();
    let city = &import.city;
    // Every piece somebody measured is laid.
    assert_eq!(import.report.inlays.1, 0, "{}", import.report);
    let measured = city.inlays().iter().filter(|it| !it.stone().is_grate());
    assert_eq!(import.report.inlays.0, measured.count());

    let square = city
        .places()
        .iter()
        .find(|place| place.name == "Piazza Tre Martiri")
        .expect("the square");
    // In the middle of the square, a sun of twelve flames inside a ring.
    let (middle, tips) = city
        .inlays()
        .iter()
        .find_map(|inlay| match *inlay {
            Inlay::Sun {
                centre,
                tips,
                rays: 12,
                ..
            } => Some((centre, tips)),
            _ => None,
        })
        .expect("the sun");
    assert!(middle.distance(square.at) < 30.0, "{middle}");
    assert!(city.inlays().iter().any(|inlay| matches!(*inlay,
        Inlay::Ring { centre, radius, .. } if centre.distance(middle) < 0.5 && radius > tips)));
    // The stripes rule the square along its length (south-east) and across
    // (other squares have stripes of their own: these are the ones here).
    let stripes: Vec<Vec2> = city
        .inlays()
        .iter()
        .filter_map(|inlay| match *inlay {
            Inlay::Stripe { from, to, .. } if from.midpoint(to).distance(middle) < 90.0 => {
                Some((to - from).normalize())
            }
            _ => None,
        })
        .collect();
    assert!(stripes.len() > 100, "{} stripes", stripes.len());
    let along = Vec2::new(1.0, -1.2).normalize();
    // But for those along the houses that stand askew, and the stone where
    // the three martyrs died.
    let askew = stripes
        .iter()
        .filter(|stripe| (0.12..0.99).contains(&stripe.dot(along).abs()))
        .count();
    assert!(askew <= 12, "{askew} stripes askew");
    // One stands on the sun: nothing was built over it.
    assert!(city.is_free(middle, BODY_RADIUS));
}

#[test]
fn the_slabs_of_the_square_of_the_three_martyrs_go_round_its_sun() {
    use rimini_domain::bed::{Bed, Courses};
    use rimini_domain::city::Paving;

    let city = &rimini().city;
    // What one walks on: the smallest of the squares drawn there.
    let paving = |x: f32, y: f32| {
        city.areas()
            .iter()
            .filter(|area| area.covers(Vec2::new(x, y)))
            .filter_map(|area| match area.kind() {
                AreaKind::Square(paving) => Some((area.outline().area(), paving)),
                _ => None,
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, paving)| paving)
    };
    // Slabs down the middle and in the bays on both sides...
    for (x, y) in [
        (98.5, -203.0),
        (59.0, -157.7),
        (54.9, -135.3),
        (85.9, -200.3),
    ] {
        assert_eq!(paving(x, y), Some(Paving::SplitSlabs), "{x}, {y}");
    }
    // ...cubes before the tower, at both ends, along the yellow house...
    for (x, y) in [
        (71.1, -142.7),
        (39.5, -111.7),
        (113.8, -205.9),
        (92.4, -166.6),
        // Into the two side streets, up to their pale thresholds.
        (92.1, -160.4),
        (54.9, -184.3),
        (53.4, -192.0),
    ] {
        assert_eq!(paving(x, y), Some(Paving::TwoToneCubes), "{x}, {y}");
    }
    let sun = city
        .inlays()
        .iter()
        .find_map(|inlay| match *inlay {
            Inlay::Sun {
                centre, towards, ..
            } => Some((centre, towards)),
            _ => None,
        })
        .expect("the sun");
    // The courses turn round the middle of the sun, wide where the Corso
    // goes and narrow at the sides; the cubes go round it and the temple.
    let mut courses = Vec::new();
    let mut circles = 0;
    for bed in city.beds() {
        match *bed {
            Bed::Squares {
                centre,
                towards,
                courses: wide,
                ..
            } => {
                assert!(centre.distance(sun.0) < 0.05 && towards.dot(sun.1) > 0.9999);
                courses.push(wide);
            }
            Bed::Rounds { .. } => circles += 1,
            _ => {}
        }
    }
    assert_eq!(courses, [Courses::Wide, Courses::Narrow]);
    assert_eq!(circles, 2);
}

#[test]
fn the_little_temple_of_saint_anthony_is_an_octagon_inside_its_rings() {
    let city = &rimini().city;
    let temple = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Temple(temple) => Some(temple),
            _ => None,
        })
        .expect("the temple");
    assert_eq!(temple.name(), Some("Tempietto di Sant'Antonio"));
    assert_eq!(temple.sides(), 8);
    // Some four and a half metres from corner to corner, under six in all.
    assert!((2.0..2.6).contains(&temple.radius()), "{}", temple.radius());
    let height = temple.walls() + temple.dome();
    assert!((5.0..7.0).contains(&height), "{height} m");
    // It stands in the middle of the ring drawn in the paving. The other one
    // does not close, and goes from one side of the porch of the church to
    // the other.
    let rings: Vec<f32> = city
        .inlays()
        .iter()
        .filter_map(|inlay| match *inlay {
            Inlay::Ring { centre, radius, .. } if centre.distance(temple.centre()) < 1.5 => {
                Some(radius)
            }
            _ => None,
        })
        .collect();
    assert_eq!(rings.len(), 1, "{rings:?}");
    assert!(rings.iter().all(|radius| *radius > temple.radius() + 0.6));
    // One of the places of the town, and no building stands where it does.
    assert!(
        city.places()
            .iter()
            .any(|place| place.name == "Tempietto di Sant'Antonio")
    );
    assert!(city.building_at(temple.centre()).is_none());
}

#[test]
fn the_clock_tower_looks_at_the_square_of_the_three_martyrs() {
    let city = &rimini().city;
    let tower = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            // There are bell towers made the same way: this is the one by its name.
            Monument::ClockTower(tower) if tower.name() == Some("Torre dell'Orologio") => {
                Some(tower)
            }
            _ => None,
        })
        .expect("the clock tower");
    assert_eq!(tower.dials(), 2);
    assert!((3.5..5.0).contains(&tower.side()), "{} m", tower.side());
    // Higher than the houses around it, which the survey puts at some fifteen metres.
    // Three photographs together put the end of its brick at 26.6 m over the
    // square and its cross some four metres further up; one alone had said 23.
    let top = tower.levels()[3];
    assert!((30.0..32.0).contains(&top), "{top} m");
    let survey = tower.survey().expect("measured part by part");
    assert!((26.0..28.0).contains(&survey.tip.1), "{} m", survey.tip.1);
    // It stands where the photographs see it, not where the map draws it.
    let seen = Vec2::new(75.2, -139.7);
    assert!(tower.centre().distance(seen) < 0.5, "{}", tower.centre());
    // The sun in the middle of the square is in front of its dials.
    let sun = city
        .inlays()
        .iter()
        .find_map(|inlay| match *inlay {
            Inlay::Sun { centre, .. } => Some(centre),
            _ => None,
        })
        .expect("the sun");
    let ahead = (sun - tower.centre()).dot(tower.towards());
    assert!(ahead > 10.0, "{ahead} m in front");
    assert!(
        city.places()
            .iter()
            .any(|place| place.name == "Torre dell'Orologio")
    );
}

#[test]
fn the_porticoes_of_the_corso_stand_on_their_piers() {
    let city = &rimini().city;
    let piers: Vec<Vec2> = city
        .props()
        .iter()
        .filter(|prop| matches!(prop.kind, PropKind::Pillar(_)))
        .map(|prop| prop.at)
        .collect();
    // Two stretches of some forty metres south-east of the square of the Three Martyrs.
    assert!(piers.len() >= 12, "{} piers", piers.len());
    for pier in &piers {
        // Each under floors that begin above the heads, and in nobody's way but its own.
        let above = city.building_at(*pier).expect("a building over the pier");
        assert!(above.base() > HEADROOM, "{pier}");
        assert!(!city.is_free(*pier, BODY_RADIUS));
    }
}

#[test]
fn the_squares_have_the_colours_they_show_from_the_air() {
    let city = &rimini().city;
    let tone = |name: &str| {
        city.areas()
            .iter()
            .filter(|area| area.name() == Some(name))
            .find_map(Area::tone)
            .unwrap_or_else(|| panic!("{name} was not seen"))
            .colour()
            .0
            .map(i32::from)
    };
    let light = |[red, green, blue]: [i32; 3]| (299 * red + 587 * green + 114 * blue) / 1000;
    // The square of the Three Martyrs is pale grey stone; piazza Cavour is
    // darker and browner. The tone of the first is that of its cubes alone, a
    // warm grey tuned on a photograph: its paler slabs are areas of their own.
    let (martyrs, cavour) = (tone("Piazza Tre Martiri"), tone("Piazza Cavour"));
    assert!(
        light(martyrs) > light(cavour) + 18,
        "{martyrs:?} against {cavour:?}"
    );
    assert!(
        martyrs.iter().max().unwrap() - martyrs.iter().min().unwrap() < 20,
        "{martyrs:?}"
    );
    assert!(cavour[0] > cavour[2] + 8, "{cavour:?}");
}

#[test]
fn palazzo_garampi_stands_on_its_seven_arches_in_piazza_cavour() {
    let city = &rimini().city;
    let palace = city
        .buildings()
        .iter()
        .find(|building| building.name() == Some("Palazzo Garampi"))
        .expect("Palazzo Garampi, in one piece");
    let front = palace.front().expect("its front on the square");
    assert_eq!(front.bays(), 7);
    // As long as the map draws it, in two stretches on one line.
    assert!((front.length() - 41.7).abs() < 0.2, "{} m", front.length());
    // Round arches of 3.88 m, measured on the photograph.
    assert!((front.radius() - 1.94).abs() < 0.03, "{} m", front.radius());
    // It looks south-east, at the square: the fountain is in front of it.
    let fountain = Vec2::new(-133.0, -18.0);
    assert!((fountain - front.from()).dot(front.towards()) > 20.0);
    // The eaves are where the photograph puts them, some 19.4 m above the square.
    assert!(
        (19.0..20.0).contains(&palace.eaves()),
        "{} m",
        palace.eaves()
    );
}

#[test]
fn the_corso_towards_the_arch_has_its_palace_its_post_office_and_its_sanctuary() {
    let city = &rimini().city;
    // The brick palace at numbers 12-16, at the corner of via Castracane:
    // its body on the corso, four floors under a hipped roof, with the wings
    // behind it around the courtyard.
    let palace = city
        .building_at(Vec2::new(208.4, -355.4))
        .expect("the palace on the corso");
    assert_eq!(palace.kind(), BuildingKind::Civic);
    assert_eq!(palace.finish(), WallFinish::Brick);
    assert_eq!(palace.levels(), 4);
    assert_eq!(palace.roof(), Some(RoofShape::Hipped));
    // Its front on the corso is 24.7 m long, its flank 16.9.
    let area = palace.outline().area();
    assert!((area - 24.7 * 16.9).abs() < 20.0, "{area}");
    assert!(city.building_at(Vec2::new(191.5, -368.7)).is_none());
    let wings = city
        .building_at(Vec2::new(178.0, -374.0))
        .expect("the wings around the courtyard");
    assert!(wings.outline().area() > 300.0);
    // The photograph puts the gutter some 15.8 m above the street.
    assert!(
        (15.2..16.3).contains(&palace.eaves()),
        "{} m",
        palace.eaves()
    );
    // The post office across via Castracane: a public building in plaster of
    // a pale straw yellow, a portico and two floors.
    let post = city
        .building_at(Vec2::new(235.7, -389.5))
        .expect("the post office");
    assert_eq!(post.kind(), BuildingKind::Civic);
    assert_eq!(post.finish(), WallFinish::Plaster);
    assert_eq!(post.wall_colour(), Colour([0xef, 0xd6, 0xae]));
    assert_eq!(post.levels(), 3);
    // The sanctuary on the square: pale faces under a tent of green metal.
    let sanctuary = city
        .building_at(Vec2::new(118.0, -181.0))
        .expect("the sanctuary of Saint Anthony");
    assert_eq!(sanctuary.kind(), BuildingKind::Church);
    assert_eq!(sanctuary.roof(), Some(RoofShape::Pyramidal));
    assert_eq!(sanctuary.wall_colour(), Colour([0xe0, 0xdb, 0xd0]));
    assert_eq!(sanctuary.roof_colour(), Some(Colour([0xa6, 0xc4, 0xa8])));
    // An octagon some 18 m across with its porch before it; a photograph
    // puts its gutter at 20 m.
    let hall = sanctuary.church().expect("its shape").measures();
    assert_eq!(hall.walls.len(), 8);
    assert!(
        (19.5..20.5).contains(&sanctuary.eaves()),
        "{} m",
        sanctuary.eaves()
    );
    // The kiosk by the arch is a kiosk, not the crown of the tree beside it.
    let kiosk = city
        .building_at(Vec2::new(271.2, -385.6))
        .expect("the kiosk of largo Giulio Cesare");
    assert_eq!(kiosk.height_source(), HeightSource::Measured);
    assert!(kiosk.eaves() < 4.0, "{} m", kiosk.eaves());
    // And the newsstand on the square is one too: a hut, not a house.
    let newsstand = city
        .building_at(Vec2::new(90.9, -203.9))
        .expect("the newsstand on the square");
    assert_eq!(newsstand.kind(), BuildingKind::Utility);
    assert_eq!(newsstand.roof(), Some(RoofShape::Pyramidal));
}

#[test]
fn the_north_of_the_corso_has_what_the_photographs_show() {
    let city = &rimini().city;
    let named = |name: &str| {
        let found: Vec<&Building> = city
            .buildings()
            .iter()
            .filter(|building| building.name() == Some(name))
            .collect();
        assert_eq!(found.len(), 1, "{name}: {} buildings", found.len());
        found[0]
    };

    // The church of the Servites is bare brick, front and side.
    let church = named("Chiesa di Santa Maria dei Servi");
    assert_eq!(church.kind(), BuildingKind::Church);
    assert_eq!(church.finish(), WallFinish::Brick);
    assert_eq!(church.height_source(), HeightSource::Measured);

    // The old Golden Eagle inn, next to palazzo Garampi: three tall floors
    // counted on the photograph, under the eaves the survey measured.
    let inn = named("Palazzo Ex Aquila d'oro");
    assert_eq!(inn.levels(), 3);
    assert_eq!(inn.height_source(), HeightSource::Measured);
    assert!((12.0..19.0).contains(&inn.eaves()), "{} m", inn.eaves());
    assert_eq!(inn.finish(), WallFinish::Plaster);
    assert_eq!(inn.wall_colour(), Colour([0xc8, 0x98, 0x7c]));

    // The houses at the head of the Corso, in front of the bridge of
    // Tiberius: pale yellow plaster, and still each body with its own height
    // (the corner house stands over the long low one along the river).
    // The corner house has the yellow of the photograph taken at noon, the
    // rest of the block that of the one taken in the evening.
    let corner = city
        .building_at(Vec2::new(-265.5, 271.0))
        .expect("the corner house");
    let by_the_river = city
        .building_at(Vec2::new(-236.0, 286.0))
        .expect("the low house along the river");
    for (house, yellow) in [
        (corner, Colour([0xdf, 0xd1, 0xab])),
        (by_the_river, Colour([0xe7, 0xcf, 0x9d])),
    ] {
        assert_eq!(house.finish(), WallFinish::Plaster);
        assert_eq!(house.wall_colour(), yellow);
        assert_eq!(house.height_source(), HeightSource::Measured);
    }
    assert_ne!(corner.id(), by_the_river.id());
    assert!(
        corner.eaves() > by_the_river.eaves() + 1.0,
        "{} m and {} m",
        corner.eaves(),
        by_the_river.eaves()
    );
    // The bridge starts a few steps away, across the street along the
    // river (its place on the map is some way along it).
    let bridge = city
        .places()
        .iter()
        .find(|place| place.name == "Ponte di Tiberio")
        .expect("the bridge");
    assert!(
        bridge.at.distance(Vec2::new(-265.5, 271.0)) < 110.0,
        "{}",
        bridge.at
    );
}

#[test]
fn the_bridge_of_tiberius_has_its_five_arches_as_they_were_measured() {
    let import = rimini();
    let city = &import.city;
    let bridge = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Bridge(bridge) if bridge.name() == Some("Ponte di Tiberio") => Some(bridge),
            _ => None,
        })
        .expect("the bridge of Tiberius");
    // Read from the town to Borgo San Giuliano: north-west, over the canal.
    let along = (bridge.to() - bridge.from()).normalize();
    assert!(along.x < -0.4 && along.y > 0.8, "{along}");
    // Six metres between the parapets (a roadway of 4.80 m and two
    // walkways of 0.60), 8.6 m from cornice to cornice.
    assert!((bridge.width() - 6.0).abs() < 1e-3);
    let survey = bridge.survey().expect("measured arch by arch");
    let overall = bridge.width()
        + 2.0 * (survey.parapet().thickness + survey.cornice().expect("a cornice").projection);
    assert!((overall - 8.6).abs() < 0.05, "{overall} m wide");
    let walk = survey.sidewalk().expect("walkways");
    assert!((bridge.width() - 2.0 * walk.width - 4.8).abs() < 0.05);

    // Five arches, the middle one the widest (10.70 m), and
    // 62.6 m from the first abutment to the last, within what a
    // photograph allows.
    let openings = survey.openings();
    assert_eq!((bridge.arches(), openings.len()), (5, 5));
    let spans: Vec<f32> = openings.iter().map(|o| o.end - o.start).collect();
    assert!((spans[2] - 10.7).abs() < 0.05, "{spans:?}");
    // and the narrowest 8.30 (Art Bonus).
    let narrowest = spans.iter().copied().fold(f32::INFINITY, f32::min);
    assert!((narrowest - 8.3).abs() < 0.05, "{spans:?}");
    // Thirty centimetres, as near as a step goes up.
    assert!((0.27..0.3).contains(&walk.height));
    assert!(spans.iter().all(|span| *span <= spans[2]));
    assert!(
        spans
            .iter()
            .all(|span| (7.5..9.0).contains(span) || *span > 10.0)
    );
    let arcade = openings[4].end - openings[0].start;
    assert!(
        (arcade - 62.6).abs() < 0.5,
        "{arcade} m between the abutments"
    );
    assert!(openings[0].start > 0.5 && openings[4].end < 67.0);
    // The piers are about half as thick as the arches are wide, and each
    // carries an aedicule that fits on it.
    let aedicule = survey.aedicule().expect("aedicules");
    for pair in openings.windows(2) {
        let pier = pair[1].start - pair[0].end;
        assert!((4.0..5.0).contains(&pier), "a pier of {pier} m");
        assert!(aedicule.width < pier);
    }
    // Turned some twelve degrees clockwise to the old stream, which came
    // from the south-west: the left of who walks to the Borgo.
    assert!((survey.shear() - 0.212_556_56).abs() < 0.02);
    assert!(survey.cutwater().expect("cutwaters").on_the_left);
    // Two of them are left, in ruins.
    let left: Vec<u8> = survey.ruins().iter().map(|ruin| ruin.pier).collect();
    assert_eq!(left, [2, 4]);
    // Every arch springs below the roadway by more than the water is: the
    // crowns stay two to three metres under the roadway, and the slabs of
    // the inscription rise over the middle arch.
    let middle = (bridge.from() + bridge.to()) * 0.5;
    let level = city
        .areas()
        .iter()
        .filter(|area| area.kind() == AreaKind::Water)
        .filter_map(Area::level)
        .fold(f32::INFINITY, f32::min);
    let drop = city.ground(middle) - level;
    // The roadway rises from the banks: 6.1 m above the sea over the
    // arches, and the water more than six metres below.
    assert!(
        (city.ground(middle) - 6.1).abs() < 0.05,
        "{}",
        city.ground(middle)
    );
    assert!((6.0..6.6).contains(&drop), "{drop} m over the water");
    let (town, borgo) = (city.ground(bridge.from()), city.ground(bridge.to()));
    assert!(
        (town - 5.6).abs() < 0.15 && (borgo - 5.17).abs() < 0.15,
        "{town} {borgo}"
    );
    for opening in openings {
        assert!((1.9..3.1).contains(&opening.crown), "{opening:?}");
        assert!(
            drop - opening.crown > 2.0,
            "an arch of {drop} - {opening:?}"
        );
    }
    let raised = survey.raised().expect("the slabs of the inscription");
    assert!(raised.from < openings[2].middle() && openings[2].start < raised.to);
    assert!(raised.height > survey.parapet().height);
    // And one still walks over it, between the parapets.
    assert!(!city.is_water(middle) && city.is_free(middle, BODY_RADIUS));
    let aside = Vec2::new(along.y, -along.x) * (bridge.width() * 0.5 + 0.4);
    assert!(!city.is_free(middle + aside, BODY_RADIUS));
    assert!(
        !import
            .report
            .left_out
            .contains_key("ponte con misure che non stanno insieme")
    );
}

#[test]
fn the_arengo_has_its_pointed_arches_its_polifore_and_its_merlons() {
    let city = &rimini().city;
    let palace = city
        .buildings()
        .iter()
        .find(|building| building.name() == Some("Palazzo dell'Arengo"))
        .expect("the Arengo, in one piece");
    let front = palace.front().expect("its front on the square");
    // Six arches 4.35 m wide and 2.60 m high: pointed, drawn from two centres.
    assert_eq!(front.bays(), 6);
    assert!(
        (front.radius() * 2.0 - 4.35).abs() < 0.03,
        "{}",
        front.radius()
    );
    assert!((front.spacing() - 5.84).abs() < 0.02, "{}", front.spacing());
    assert!((front.crown() - 6.15).abs() < 0.02, "{}", front.crown());
    let (radius, beyond) = front.arch().arcs(front.radius());
    assert!((radius - 2.64).abs() < 0.03 && (beyond - 0.47).abs() < 0.03);
    // Its other walls are made like the front (the merlons go round, as the
    // photograph from the air shows); nobody has seen their windows yet.
    assert_eq!(front.sides().map(<[_]>::len), Some(0));
    // As long as the map draws it, next to Palazzo Garampi and looking the same way.
    assert!((front.length() - 39.0).abs() < 0.2, "{} m", front.length());
    let garampi = city
        .buildings()
        .iter()
        .find(|building| building.name() == Some("Palazzo Garampi"))
        .and_then(Building::front)
        .expect("Palazzo Garampi");
    assert!(front.towards().dot(garampi.towards()) > 0.99);
    assert!(front.to().distance(garampi.from()) < 12.0);
    // Four polifore of 5, 6, 6 and 5 lights; seventeen swallowtail merlons.
    let lights: Vec<u8> = front
        .polifore()
        .iter()
        .map(|window| window.lights)
        .collect();
    assert_eq!(lights, [5, 6, 6, 5]);
    let merlons = front.battlements().expect("its merlons");
    assert_eq!(merlons.merlons, 17);
    assert!(matches!(
        merlons.shape,
        rimini_domain::front::Merlon::Swallowtail { .. }
    ));
    // The parapet is where the photograph puts it, some 21.9 m above the square.
    assert!((palace.eaves() - 21.9).abs() < 0.3, "{} m", palace.eaves());
}

#[test]
fn the_fontana_della_pigna_and_the_monument_stand_in_piazza_cavour() {
    let city = &rimini().city;
    let fountain = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Fountain(fountain) => Some(fountain),
            _ => None,
        })
        .expect("the Fontana della Pigna");
    assert_eq!(fountain.name(), Some("Fontana della Pigna"));
    // Two basins, the lower one as wide as the map and the photograph from
    // the air draw it; two drums; the pine cone at 4.65 m.
    let basins = fountain.basins();
    assert_eq!((basins.len(), fountain.drums().len()), (2, 2));
    assert!((basins[0].radius - 3.45).abs() < 1e-4 && (basins[1].radius - 2.55).abs() < 1e-4);
    assert!((fountain.height() - 4.65).abs() < 1e-4);
    assert_eq!(fountain.spout_points().len(), 15);
    // The map draws its outline with the same radius, within a hand.
    let drawn = fountain.outline().points()[0].distance(fountain.centre());
    assert!((drawn - 3.48).abs() < 0.1, "{drawn}");
    // No plain fountain stands in the same place.
    assert!(!city.props().iter().any(|prop| {
        prop.kind == PropKind::Fountain && prop.at.distance(fountain.centre()) < 3.0
    }));
    let statue = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Statue(statue) => Some(statue),
            _ => None,
        })
        .expect("the monument in front of the town hall");
    assert_eq!(statue.name(), Some("Monumento a Paolo V"));
    assert!((statue.height() - 7.75).abs() < 1e-4);
    // Thirteen metres from the fountain, and looking away from the theatre.
    let apart = statue.centre().distance(fountain.centre());
    assert!((apart - 13.0).abs() < 0.3, "{apart}");
    assert!(statue.towards().x > 0.5 && statue.towards().y > 0.3);
    // One walks between the two, not through either; both are places to go to.
    let between = statue.centre().midpoint(fountain.centre());
    assert!(city.is_free(between, BODY_RADIUS));
    // (The rim of the basin and the foot of the pedestal are what stops.)
    assert!(!city.is_free(statue.centre() + Vec2::X * 1.4, BODY_RADIUS));
    assert!(!city.is_free(fountain.centre() + Vec2::X * 3.3, BODY_RADIUS));
    for name in ["Fontana della Pigna", "Monumento a Paolo V"] {
        assert!(city.places().iter().any(|place| place.name == name));
    }
}

/// What somebody saw open in the walls of a building, wall after wall
/// along its outline: polifore, single openings, flights of steps.
fn seen_in_the_walls(building: &Building, front: &ArcadeFront) -> (usize, usize, usize) {
    building
        .outline()
        .edges()
        .map(|(from, to)| {
            let along = (to - from).normalize_or_zero();
            front.openings_along(from, along, from.distance(to))
        })
        .fold((0, 0, 0), |(polifore, arched, stairs), seen| {
            (
                polifore + seen.polifore.len(),
                arched + seen.arched.len(),
                stairs + usize::from(seen.stair.is_some()),
            )
        })
}

#[test]
fn the_arengo_is_closed_on_every_side_and_its_tower_stands_behind_it() {
    let city = &rimini().city;
    let palace = city
        .buildings()
        .iter()
        .find(|building| building.name() == Some("Palazzo dell'Arengo"))
        .expect("the Arengo, in one piece");
    let front = palace.front().expect("its front on the square");
    assert!(!front.is_walled() && front.sides().is_some());
    // The quadrifora of the hall on the flank towards Palazzo Garampi and
    // the stair that climbs along it; three bifore and a window at the back.
    assert_eq!(seen_in_the_walls(palace, front), (4, 1, 1));
    // The tower: a building of its own with no arcade, taller than the
    // palace by more than eight metres, three merlons on its short faces.
    let tower = city
        .buildings()
        .iter()
        .filter(|building| building.front().is_some_and(ArcadeFront::is_walled))
        // (The body between the two palaces has no arcade either.)
        .max_by(|one, other| one.eaves().total_cmp(&other.eaves()))
        .expect("the bell tower of the Arengo");
    assert!(
        tower
            .outline()
            .centroid()
            .distance(palace.outline().centroid())
            < 25.0
    );
    assert!(tower.eaves() > palace.eaves() + 8.0, "{} m", tower.eaves());
    let dress = tower.front().expect("what dresses it");
    let merlons = dress.battlements().expect("its merlons");
    assert_eq!(merlons.merlons, 3);
    assert!((dress.length() - 3.1).abs() < 0.2, "{} m", dress.length());
    // A bifora under the merlons on each of its four faces; on the face
    // towards the square four slits and the doorway at the top of the stair.
    assert_eq!(seen_in_the_walls(tower, dress), (4, 5, 0));
    let stair = palace
        .outline()
        .edges()
        .find_map(|(from, to)| {
            let along = (to - from).normalize_or_zero();
            front.openings_along(from, along, from.distance(to)).stair
        })
        .expect("the stair");
    // The landing of the stair is the sill of that doorway, each building
    // at the level it stands at.
    let landing = level(city.terrain(), palace) + front.floor() + stair.top;
    let sill = tower
        .outline()
        .edges()
        .flat_map(|(from, to)| {
            let along = (to - from).normalize_or_zero();
            dress.openings_along(from, along, from.distance(to)).arched
        })
        .find(|opening| opening.filling == Filling::Doorway)
        .map(|door| level(city.terrain(), tower) + dress.floor() + door.sill)
        .expect("the doorway");
    assert!(
        (landing - sill).abs() < 0.02,
        "{landing} m against {sill} m"
    );
}

#[test]
fn the_station_stands_in_its_bodies_with_the_front_somebody_measured() {
    use rimini_domain::elevation::{BayKind, Face};

    let import = rimini();
    assert!(
        !import
            .report
            .left_out
            .contains_key("prospetto che non entra nel suo edificio")
    );
    let city = &import.city;
    let bodies: Vec<_> = city
        .buildings()
        .iter()
        .filter(|building| building.name() == Some("Stazione di Rimini"))
        .collect();
    // Fourteen bodies along 280 m. Two passages go through: the one at 68 m
    // cuts the ends of two bodies, the one at 260 m a body in three.
    assert_eq!(bodies.len(), 18, "{}", bodies.len());
    assert_eq!(bodies.iter().filter(|body| body.base() > 2.0).count(), 3);
    assert!(bodies.iter().all(|body| body.elevation().is_some()));
    let footprint: f32 = bodies.iter().map(|body| body.outline().area()).sum();
    // As much ground as the map draws, within one in a hundred: its small steps are levelled.
    assert!((footprint - 3967.0).abs() < 40.0, "{footprint} m²");
    let across = |body: &&&Building| {
        let elevation = body.elevation().expect("measured");
        (elevation.extent().0 * 10.0).round() as i32
    };
    // The body in the middle: three doorways 6.5 m high under the clock, a
    // door and a window at each end, between banded pilasters; its cornice
    // at 9.8 m, its roof behind an attic, the parapet at 11.8 m.
    let middle = bodies
        .iter()
        .find(|body| {
            body.elevation()
                .is_some_and(|found| found.clock().is_some())
        })
        .expect("the body with the clock");
    let front = middle.elevation().expect("measured");
    let kinds = |kind: BayKind| {
        front
            .bays(Face::Front)
            .iter()
            .filter(|bay| bay.kind == kind)
            .count()
    };
    assert_eq!(
        (
            kinds(BayKind::Portal),
            kinds(BayKind::Door),
            kinds(BayKind::Window)
        ),
        (3, 2, 2)
    );
    assert!((front.extent().1 - front.extent().0 - 19.0).abs() < 0.1);
    assert!((middle.eaves() - 11.0).abs() < 1e-3 && (front.attic() - 1.22).abs() < 1e-3);
    let parapet = front.parapet().expect("a parapet");
    assert!((middle.eaves() + parapet.height - 11.76).abs() < 1e-3);
    assert_eq!(front.pilasters().len(), 2);
    assert_eq!(front.quoins(), Some(1.4));
    // It looks at the square, to the south-west.
    assert!(front.towards().x < -0.5 && front.towards().y < -0.8);
    // On either side a low link with five doorways, then a pavilion of two floors.
    let mut ordered = bodies.clone();
    ordered.sort_by_key(|body| across(&body));
    let place = ordered
        .iter()
        .position(|body| body.id() == middle.id())
        .expect("in the row");
    for link in [ordered[place - 1], ordered[place + 1]] {
        let found = link.elevation().expect("measured");
        assert_eq!(found.bays(Face::Front).len(), 5);
        assert!(
            found
                .bays(Face::Front)
                .iter()
                .all(|bay| bay.kind == BayKind::Portal)
        );
        assert!((link.eaves() - 5.41).abs() < 1e-3 && link.levels() == 1);
    }
    for pavilion in [ordered[place - 2], ordered[place + 2]] {
        assert_eq!(pavilion.levels(), 2);
        assert_eq!(
            pavilion
                .elevation()
                .expect("measured")
                .bays(Face::Front)
                .len(),
            6
        );
    }
    // One walks through the passage at the end of the north-west wing.
    let station = city
        .places()
        .iter()
        .find(|place| place.name == "Stazione di Rimini")
        .expect("a place to go to");
    assert!(city.building_at(station.at).is_some());
}

#[test]
fn the_houses_at_the_head_of_the_corso_stand_each_on_its_own() {
    use rimini_domain::lot::Shutters;
    let import = rimini();
    let (city, report) = (&import.city, &import.report);
    // Every house somebody described inside a block stands: a slip of the
    // pen in the corrections shows here, with its reason.
    assert!(report.houses.0 >= 4, "{:?}", report.houses);
    let refused: Vec<_> = report
        .left_out
        .iter()
        .filter(|(reason, _)| reason.starts_with("casa "))
        .collect();
    assert_eq!(report.houses.1, 0, "{refused:?}");

    // The yellow corner house in front of the bridge of Tiberius: three
    // floors under a hipped roof, green shutters, as long towards the river
    // as the wall of the map up to its first bend (twelve metres on the
    // photograph from the street), eight deep, the eaves measured twice.
    let corner = city
        .building_at(Vec2::new(-265.4, 271.2))
        .expect("the corner house");
    let lot = corner.lot().expect("a house somebody described");
    assert!((lot.width() - 11.65).abs() < 0.1, "{} m", lot.width());
    assert!((lot.depth() - 8.0).abs() < 1e-3);
    assert_eq!(
        lot.look().shutters,
        Shutters::Painted(Colour([0x3b, 0x61, 0x53]))
    );
    assert!((corner.eaves() - 11.3).abs() < 1e-3, "{}", corner.eaves());
    assert_eq!(corner.levels(), 3);
    assert_eq!(corner.roof(), Some(RoofShape::Hipped));
    assert_eq!(corner.wall_colour(), Colour([0xdf, 0xd1, 0xab]));
    assert!(
        corner.outline().area() < 100.0,
        "{}",
        corner.outline().area()
    );

    // Next to it on the Corso, the lower and paler palace: its own
    // building, with its own colour and roof.
    let palace = city
        .building_at(Vec2::new(-255.1, 264.3))
        .expect("the palace on the Corso");
    assert_ne!(palace.id(), corner.id());
    assert!(palace.lot().is_some_and(|lot| lot.width() > 16.0));
    assert!((palace.eaves() - 8.6).abs() < 1e-3, "{}", palace.eaves());
    assert_eq!(palace.wall_colour(), Colour([0xee, 0xd2, 0xa2]));
    assert!(palace.eaves() < corner.eaves() - 1.0);

    // Along the river, the low body of two floors.
    let low = city
        .building_at(Vec2::new(-256.0, 278.1))
        .expect("the low body along the river");
    assert_eq!(low.levels(), 2);
    assert!(low.lot().is_some() && low.eaves() < corner.eaves() - 2.0);

    // Across the lane, the former church of Santa Maria ad Nives: bare
    // brick, told from the plastered palace it shares its block with.
    let church = city
        .building_at(Vec2::new(-243.9, 242.4))
        .expect("Santa Maria ad Nives");
    assert_eq!(church.kind(), BuildingKind::Church);
    assert_eq!(church.finish(), WallFinish::Brick);
    assert!(church.lot().is_some());
    let neighbour = city
        .building_at(Vec2::new(-224.0, 263.5))
        .expect("the rest of its block");
    assert_ne!(neighbour.id(), church.id());
    assert_eq!(neighbour.kind(), BuildingKind::House);
}

#[test]
fn the_trees_are_those_of_the_map_and_those_seen_from_the_air_each_with_its_size() {
    use rimini_domain::geo::LatLon;
    use rimini_domain::tree::{Source, TreeForm};

    let import = rimini();
    let (city, count) = (&import.city, import.report.trees);
    let trees: Vec<_> = city
        .props()
        .iter()
        .filter_map(|prop| match prop.kind {
            PropKind::Tree(tree) => Some((prop.at, tree)),
            _ => None,
        })
        .collect();
    assert_eq!(trees.len(), count.all());
    // The map has some 150 trees and 76 rows; the survey adds those it does not have.
    assert!(count.mapped > 120 && count.in_rows > 500, "{count:?}");
    assert!(count.seen > 600, "{count:?}");
    // No measure of the file is nonsense, and few trees of the survey fall on a building.
    assert_eq!(count.bad_measures, 0);
    assert!(count.left_out * 20 < count.seen, "{count:?}");
    // Most trees are as tall as they were measured, not as tall as a guess.
    assert!(count.with_height * 10 > count.all() * 7, "{count:?}");
    // Nothing stands in the water.
    let wet = |at: Vec2| {
        city.areas()
            .iter()
            .any(|area| area.kind() == AreaKind::Water && area.covers(at))
    };
    assert!(trees.iter().all(|(at, _)| !wet(*at)));
    // Not all alike: every habit but the palm is somewhere in town, and sizes go from saplings to giants.
    for form in [
        TreeForm::Plane,
        TreeForm::Linden,
        TreeForm::HolmOak,
        TreeForm::StonePine,
        TreeForm::Cypress,
        TreeForm::Broadleaf,
        TreeForm::Conifer,
    ] {
        assert!(
            trees.iter().any(|(_, tree)| tree.form() == form),
            "{form:?}"
        );
    }
    let heights: Vec<f32> = trees.iter().map(|(_, tree)| tree.height()).collect();
    let (shortest, tallest) = heights
        .iter()
        .fold((f32::INFINITY, 0.0_f32), |(low, high), height| {
            (low.min(*height), high.max(*height))
        });
    assert!(
        shortest < 5.0 && tallest > 20.0 && tallest <= 45.0,
        "{shortest}..{tallest}"
    );

    // The plane of the Malatesta in piazza Malatesta: the map names it and says how tall and how thick.
    let plane = trees
        .iter()
        .map(|(_, tree)| tree)
        .find(|tree| tree.form() == TreeForm::Plane && tree.form_source() == Source::Map)
        .expect("the plane the map names");
    assert_eq!((plane.height(), plane.height_source()), (20.0, Source::Map));
    assert!((plane.trunk() - 1.27).abs() < 0.02, "{}", plane.trunk());

    // Parco Cervi, by the Arch of Augustus: stone pines along the town wall (the map says needles, the
    // survey of the Region's gardens says pines), rows of lindens in the lawn, all measured from the air.
    let at = |lat: f64, lon: f64| {
        city.projection()
            .to_plan(LatLon::new(lat, lon).expect("a place"))
    };
    let near = |place: Vec2, reach: f32| {
        trees
            .iter()
            .filter(move |(at, _)| at.distance(place) < reach)
            .map(|(_, tree)| *tree)
    };
    let by_the_wall = at(44.057_735, 12.573_064);
    let pines: Vec<_> = near(by_the_wall, 45.0)
        .filter(|tree| tree.form() == TreeForm::StonePine)
        .collect();
    assert!(pines.len() >= 5, "{} pines by the wall", pines.len());
    assert!(pines.iter().all(rimini_domain::tree::Tree::evergreen));
    let measured: Vec<_> = pines
        .iter()
        .filter(|tree| tree.height_source() == Source::Survey)
        .collect();
    assert!(measured.len() >= 4);
    assert!(
        measured
            .iter()
            .all(|tree| tree.height() > 5.0 && tree.height() < 20.0 && tree.crown() > 3.0)
    );
    let in_the_lawn = at(44.056_95, 12.572_55);
    let lindens = near(in_the_lawn, 60.0)
        .filter(|tree| tree.form() == TreeForm::Linden)
        .count();
    assert!(lindens >= 12, "{lindens} lindens in rows");
    assert!(
        import.report.to_string().contains("alberi: "),
        "{}",
        import.report
    );
}

#[test]
fn the_parcels_of_the_cadastre_tell_the_houses_of_the_blocks_by_the_bridge() {
    let import = rimini();
    let (city, report) = (&import.city, &import.report);
    // Twenty-two fronts taken from the parcels around the head of the
    // Corso, besides the houses written by hand: all of them stand.
    assert!(report.houses.0 >= 26, "{:?}", report.houses);
    assert_eq!(report.houses.1, 0, "{:?}", report.left_out);
    // Across the Corso from the yellow corner house, the block the map
    // draws whole from the bridge to the Servites is now its houses: each
    // a building of its own, as high as the survey measured over it.
    let by_the_bridge: Vec<&Building> = city
        .buildings()
        .iter()
        .filter(|building| building.lot().is_some())
        .filter(|building| {
            let middle = building.outline().interior_point();
            middle.distance(Vec2::new(-285.0, 250.0)) < 45.0 && middle.x < -268.0
        })
        .collect();
    assert!(by_the_bridge.len() >= 4, "{} houses", by_the_bridge.len());
    for house in &by_the_bridge {
        assert_eq!(house.kind(), BuildingKind::House);
        assert_eq!(house.height_source(), HeightSource::Measured);
        assert!(house.outline().area() >= 8.0);
    }
    // Nobody described them, but the one on the corner of the Corso: what
    // the others look like is still the dice.
    let described = by_the_bridge.iter().filter(|house| {
        let look = house.lot().expect("a lot").look();
        look.levels.is_some() || look.bays.is_some() || look.wall_colour.is_some()
    });
    assert_eq!(described.count(), 1);
    let ids: std::collections::BTreeSet<_> = by_the_bridge.iter().map(|house| house.id()).collect();
    assert_eq!(ids.len(), by_the_bridge.len());
}

#[test]
fn the_arch_of_augustus_stands_as_it_is_today_where_the_picture_from_the_air_shows_it() {
    use rimini_domain::gate::Order;
    use rimini_domain::ruin::{FaceRuin, Make, Piece};

    let import = rimini();
    let city = &import.city;
    let arch = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Arch(arch) if arch.name() == Some("Arco d'Augusto") => Some(arch),
            _ => None,
        })
        .expect("the arch of Augustus");
    let survey = arch.survey().expect("measured on the photographs");
    // 15.2 m wide at its foot and 4.1 m thick, the sill of the merlons 17.5 m
    // high and their tops 19 m; an opening of 8.84 m with its crown 10.15 m
    // up: four photographs worked out together, with the width of the opening
    // the town publishes as their scale.
    assert!((arch.width() - 15.2).abs() < 1e-3 && (arch.depth() - 4.1).abs() < 1e-3);
    assert!((arch.height() - 17.5).abs() < 1e-3 && (survey.crown().top - 19.0).abs() < 1e-3);
    assert!((arch.opening_width() - 8.84).abs() < 1e-3);
    assert!((arch.opening_height() - 10.15).abs() < 1e-3);
    // The face towards Rome has its columns whole, the one towards the town
    // has broken shafts and brick from 9.6 m up; seven merlons.
    assert_eq!(survey.outer().order, Order::Whole);
    assert_eq!(survey.inner().order, Order::Broken(8.3));
    assert!(survey.outer().stone > 15.0 && survey.inner().stone < 10.0);
    assert_eq!(survey.crown().merlons, 7);
    // Stone by stone: more than a hundred on each face, some broken, some
    // missing; the architrave in pieces outside, and no podium where the
    // brick core shows at the foot of the north-east pier, towards the town.
    let ruin = survey.ruin().expect("read stone by stone");
    let count = |pieces: &[Piece], make: Make| pieces.iter().filter(|p| p.make == make).count();
    let (outer, inner) = (ruin.outer(), ruin.inner());
    assert!(count(&outer.pieces, Make::Stone) > 120 && count(&inner.pieces, Make::Stone) > 90);
    assert!(count(&outer.pieces, Make::Broken) > 15 && count(&inner.pieces, Make::Hole) > 8);
    let runs = |face: &FaceRuin| {
        let along = face.architrave.iter().map(|s| s.along.1 - s.along.0);
        along.sum::<f32>()
    };
    assert!(runs(outer) < 7.0 && runs(inner) > 9.5);
    assert_eq!((outer.bare, inner.bare), ([false, true], [false, true]));
    let last = |face: &FaceRuin, side: usize| face.drums[side].last().map(|drum| drum.0);
    assert!(last(outer, 0) > Some(11.0) && last(inner, 0) < Some(8.4));
    // Two rows of seven merlons on top, each a shaft and its grey cap; walls of brick at both ends and the
    // core of one that lost its bricks beyond, to the south-west.
    let over = |mass: &&Piece| mass.outline.iter().all(|point| point.y > 17.0);
    assert_eq!(ruin.masses().iter().filter(over).count(), 28);
    let core = ruin.masses().iter().filter(|m| m.make == Make::Rubble);
    assert!(core.map(|m| m.bounds().0.x).fold(0.0, f32::min) < -16.5);
    // Its outer face looks south-east, down the road to Rome; the wall runs
    // north-east, and the way through goes into town.
    let (across, through) = (arch.across(), arch.through());
    assert!(across.x > 0.7 && across.y > 0.5, "{across}");
    assert!(through.x < -0.5 && through.y > 0.7, "{through}");
    // The map draws as its footprint the bases of the towers and the
    // paving between them: the arch stands some five metres from the
    // middle of that, towards the town.
    let drawn = city
        .places()
        .iter()
        .find(|place| place.name == "Arco d'Augusto")
        .expect("a place to go to")
        .at;
    let off = arch.centre() - drawn;
    assert!((4.0..6.0).contains(&off.length()), "{off}");
    assert!(off.dot(through) > 3.5, "{off}");
    // One walks under it from the Corso to the road outside, and not
    // into its piers, the stumps of the walls or what is left of a tower.
    let at = |along: f32, inwards: f32| arch.centre() + across * along + through * inwards;
    for inwards in [-12.0, -4.0, 0.0, 4.0, 12.0] {
        assert!(city.is_free(at(0.0, inwards), BODY_RADIUS), "{inwards}");
        assert!(city.is_free(at(3.5, inwards), BODY_RADIUS), "{inwards}");
    }
    assert!(!city.is_free(at(6.0, 1.9), BODY_RADIUS), "a pier");
    assert!(!city.is_free(at(-6.0, -1.9), BODY_RADIUS), "the other pier");
    assert!(
        !city.is_free(at(10.0, -0.9), BODY_RADIUS),
        "the stump to the north-east"
    );
    assert!(
        !city.is_free(at(-14.0, -0.9), BODY_RADIUS),
        "the ruin to the south-west"
    );
    // The big blocks of sandstone beyond the walls, in front of them.
    assert!(
        !city.is_free(at(19.0, -2.3), BODY_RADIUS),
        "the blocks to the north-east"
    );
    // What the map calls town walls beside it are low remains, not walls
    // seven metres high with merlons.
    let beside: Vec<_> = city
        .barriers()
        .iter()
        .filter(|barrier| {
            barrier
                .line()
                .points()
                .iter()
                .any(|point| point.distance(arch.centre()) < 25.0)
        })
        .collect();
    assert!(beside.len() >= 2, "{} barriers", beside.len());
    assert!(
        beside.iter().all(|barrier| barrier.height() < 1.5),
        "{:?}",
        beside
            .iter()
            .map(|b| (b.kind(), b.height()))
            .collect::<Vec<_>>()
    );
    // And the report has nothing to say against its measures.
    assert!(!format!("{:?}", import.report).contains("porta con misure"));
}

#[test]
fn piazza_cavour_is_paved_in_porphyry_with_its_kerbs_and_the_ring_of_the_fountain() {
    use rimini_domain::city::Paving;
    use rimini_domain::inlay::Stone;

    let import = rimini();
    let city = &import.city;
    // The square: porphyry cubes in arcs, in the colour seen from the air.
    let squares: Vec<&Area> = city
        .areas()
        .iter()
        .filter(|area| area.name() == Some("Piazza Cavour"))
        .collect();
    assert!(squares.len() >= 2, "{} outlines", squares.len());
    for square in &squares {
        assert_eq!(square.kind(), AreaKind::Square(Paving::Porphyry));
    }
    assert!(squares.iter().any(|square| square.tone().is_some()));
    // Whatever else is paved in stone in town says which stone: the roads
    // of asphalt are the only ones a kerb lower.
    assert!(
        city.streets()
            .iter()
            .filter(|street| street.is_carriageway())
            .all(|street| !street.paving().is_stone())
    );
    // The fountain stands inside a ring of grey slabs, where its bollards are.
    let fountain = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Fountain(fountain) => Some(fountain.centre()),
            _ => None,
        })
        .expect("the fountain");
    let ring = city
        .inlays()
        .iter()
        .find_map(|inlay| match *inlay {
            Inlay::Ring {
                centre,
                radius,
                stone: Stone::Grey,
                ..
            } if centre.distance(fountain) < 0.5 => Some(radius),
            _ => None,
        })
        .expect("the ring around the fountain");
    assert!((ring - 4.4).abs() < 0.01, "{ring}");
    // The kerb before palazzo Garampi: grey, 5.8 m from the palace, along
    // its front (which looks south-east) for nearly fifty metres.
    let garampi = city
        .building_at(Vec2::new(-120.0, 35.0))
        .expect("palazzo Garampi");
    let kerb = city
        .inlays()
        .iter()
        .filter_map(|inlay| match *inlay {
            Inlay::Stripe {
                from,
                to,
                stone: Stone::Grey,
                ..
            } => Some((from, to)),
            _ => None,
        })
        .filter(|(from, to)| garampi.outline().distance_to_edge(from.midpoint(*to)) < 8.0)
        .max_by(|a, b| a.0.distance(a.1).total_cmp(&b.0.distance(b.1)))
        .expect("a grey kerb");
    let (length, away) = (
        kerb.0.distance(kerb.1),
        garampi.outline().distance_to_edge(kerb.0.midpoint(kerb.1)),
    );
    assert!((40.0..55.0).contains(&length), "{length} m of kerb");
    assert!((away - 5.8).abs() < 0.8, "{away} m from the palace");
    // Lane lines only where the map counts lanes or traffic meets: via
    // Verdi, one way and never counted, has none.
    let verdi = city
        .streets()
        .iter()
        .find(|street| street.name() == Some("Via Giuseppe Verdi"))
        .expect("via Verdi");
    assert_eq!(verdi.lined_lanes(), 1);
}

#[test]
fn the_galli_theatre_stands_as_it_was_rebuilt_with_what_was_measured_of_it() {
    let import = rimini();
    let city = &import.city;
    let named: Vec<&Building> = city
        .buildings()
        .iter()
        .filter(|building| building.name() == Some("Teatro Amintore Galli"))
        .collect();
    assert_eq!(named.len(), 1, "one building, not its bodies one by one");
    let theatre = named[0];
    let house = theatre.playhouse().expect("its measures hold together");
    let measures = house.measures();
    assert!(!format!("{:?}", import.report).contains("teatro con misure"));

    // As long as the picture from the air shows it, and as an old
    // description tells it with its steps (85.50 m); wider in the middle.
    assert!((house.depth() - 84.3).abs() < 0.1);
    assert!((85.0..86.0).contains(&(house.depth() + measures.steps.1 * 3.5)));
    let widths: Vec<f32> = measures.bodies.iter().map(|body| body.width).collect();
    assert_eq!(widths.len(), 3);
    assert!(widths[1] > widths[0] + 3.0 && widths[1] > widths[2] + 3.0);
    // The hall and the stage were built again in a redder brick.
    assert!(measures.bodies[0].upper.is_none());
    assert!(measures.bodies[1].upper.is_some() && measures.bodies[2].upper.is_some());
    assert_eq!(theatre.finish(), WallFinish::Brick);

    // The front: five arches between six columns, the eaves 22.5 m above
    // the square, the ridge where the Region measured it (31.4 m).
    assert_eq!(house.columns().count(), 6);
    assert_eq!(house.axes().count(), 5);
    assert!((house.spacing() - 6.1).abs() < 0.1);
    assert!((theatre.eaves() - 22.55).abs() < 0.05);
    assert!((house.ridge() - 31.4).abs() < 0.1);
    // It looks down the square, towards the statue of Paul V.
    let place = |name: &str| {
        let found = city.places().iter().find(|place| place.name == name);
        found.unwrap_or_else(|| panic!("no {name}")).at
    };
    let middle = house.at(0.0, 0.0);
    let square = place("Piazza Cavour") - middle;
    assert!(square.normalize().dot(measures.towards) > 0.9, "{square}");

    // The flanks: fourteen bays each; the first is the open end of the
    // portico. Towards piazza Malatesta there are the windows and the doors
    // of the photograph, towards via Poletti only what is seen from above.
    let flanks = &measures.flanks;
    assert_eq!((flanks.left.len(), flanks.right.len()), (14, 14));
    let open = |bay: &Bay| bay.ground == Ground::Open;
    for bays in [&flanks.left, &flanks.right] {
        assert!(open(&bays[0]) && !bays[1..].iter().any(open));
    }
    let doors = |bays: &[Bay]| {
        let is_door = |bay: &&Bay| matches!(bay.ground, Ground::Door | Ground::DoorAndSmall);
        bays.iter().filter(is_door).count()
    };
    assert_eq!((doors(&flanks.left), doors(&flanks.right)), (0, 4));
    // Of the stage nobody has seen the openings: its arches are blind.
    let stage = |bay: &&Bay| bay.at > 63.0;
    for bays in [&flanks.left, &flanks.right] {
        assert_eq!(bays.iter().filter(stage).count(), 4);
        assert!(
            bays.iter()
                .filter(stage)
                .all(|bay| bay.above == Above::Blank)
        );
    }

    // It is a solid thing one walks around: the square in front, the two
    // sides and the back are free, the hall is not.
    let free = |x: f32, depth: f32| city.is_free(house.at(x, depth), BODY_RADIUS);
    assert!(free(0.0, -3.0) && free(-19.0, 20.0) && free(19.0, 20.0));
    assert!(free(0.0, house.depth() + 3.0));
    assert!(!free(0.0, 40.0) && !free(17.0, 48.0));
    // And it does not stand on its neighbour across the street.
    let podesta = city
        .buildings()
        .iter()
        .find(|building| building.name() == Some("Palazzo del Podestà"))
        .expect("the palace beside it");
    let nearest = theatre
        .outline()
        .points()
        .iter()
        .map(|corner| podesta.outline().distance_to_edge(*corner))
        .fold(f32::INFINITY, f32::min);
    assert!((2.0..8.0).contains(&nearest), "{nearest} m apart");
}

#[test]
fn the_steps_of_the_palaces_in_piazza_cavour_meet_its_paving() {
    use rimini_domain::front::TreadKind;

    let city = &rimini().city;
    // The big steps before the Arengo rise twenty centimetres each.
    let highest = 0.23;
    for name in ["Palazzo Garampi", "Palazzo dell'Arengo"] {
        let palace = city
            .buildings()
            .iter()
            .find(|building| building.name() == Some(name))
            .expect(name);
        let front = palace.front().expect("its front on the square");
        let stands = level(city.terrain(), palace);
        let treads = front.treads(&|point| city.ground(point) - stands);
        // In front of every arch one climbs from the paving to the floor,
        // and no rise on the way is higher than a step.
        for axis in front.axes() {
            // (The last arch of Palazzo Garampi opens on the street.)
            let on_the_street = !(front.raised().0..front.raised().1).contains(&axis);
            let mut at = city.ground(front.at(axis, -9.0));
            let mut rises = 0;
            for hand in -450..100_i16 {
                // Never on the very line where two slabs meet.
                let point = front.at(axis, f32::from(hand) * 0.02 + 0.007);
                let tread = treads
                    .iter()
                    .filter(|tread| {
                        let plan = rimini_domain::shape::Polygon::new(tread.plan);
                        plan.is_ok_and(|plan| plan.contains(point))
                    })
                    .map(|tread| tread.top + stands)
                    .fold(city.ground(point), f32::max);
                assert!(
                    tread - at < highest && at - tread < 0.02,
                    "{name}: from {at} to {tread} at {axis}, {hand}"
                );
                rises += i32::from(tread - at > 0.05);
                at = tread;
            }
            if on_the_street {
                assert_eq!(rises, 0, "{name}: a step at {axis}");
                continue;
            }
            assert!((4..=6).contains(&rises), "{name}: {rises} steps at {axis}");
            assert!((at - stands - front.floor()).abs() < 1e-3);
        }
        // The Arengo has its terrace, Palazzo Garampi has none.
        let terrace = treads.iter().any(|tread| tread.kind == TreadKind::Terrace);
        assert_eq!(terrace, name == "Palazzo dell'Arengo");
    }
}

#[test]
fn palazzo_garampi_is_closed_on_every_side_and_its_portico_turns_into_the_corso() {
    use rimini_domain::front::{Beyond, Hand};

    let city = &rimini().city;
    let palace = city
        .buildings()
        .iter()
        .find(|building| building.name() == Some("Palazzo Garampi"))
        .expect("Palazzo Garampi, in one piece");
    let front = palace.front().expect("its front on the square");
    // Every other wall is made like the front, and the front lies on its own.
    assert!(front.sides().is_some());
    for end in [front.from(), front.to()] {
        assert!(palace.outline().distance_to_edge(end) < 0.05, "{end}");
    }
    // Towards the Corso: three arches as long as the wall the map draws,
    // the portico on the street behind them.
    let (corso, length) = front.flank(Hand::Right).expect("the flank on the Corso");
    assert_eq!((corso.arches.len(), corso.beyond), (3, Beyond::Street));
    assert!((length - 20.7).abs() < 0.1, "{length} m");
    assert!((front.length() - front.raised().1 - 6.0).abs() < 1e-3);
    // The street is lower than the floor of the portico, and near it.
    let stands = level(city.terrain(), palace);
    for along in [1.0, 8.0, 15.0, 20.0] {
        let street = city.ground(front.beside(Hand::Right, along, 0.0)) - stands;
        assert!((-0.5..0.3).contains(&street), "{street} m at {along}");
    }
    // Towards the Arengo: the arch the portico ends with.
    let (end, _) = front.flank(Hand::Left).expect("the end of the portico");
    assert_eq!((end.arches.len(), end.beyond), (1, Beyond::End));
    // Read wall by wall, as the world is built: both flanks, the way out.
    let (mut arches, mut ways_out) = (0, 0);
    for (from, to) in palace.outline().edges() {
        let (along, long) = ((to - from).normalize_or_zero(), from.distance(to));
        let turned = front.turned_along(from, along, long);
        arches += turned.map_or(0, |turned| turned.arches.len());
        ways_out += i32::from(front.exit_along(from, along, long).is_some());
    }
    assert_eq!((arches, ways_out), (4, 1));
}

#[test]
fn the_arcs_of_piazza_cavour_face_the_theatre_and_go_round_the_fountain() {
    use rimini_domain::bed::Bed;

    let import = rimini();
    let city = &import.city;
    // Every part that was written makes sense and is in the city.
    assert_eq!(import.report.beds, (city.beds().len(), 0));
    let theatre = city
        .buildings()
        .iter()
        .find(|building| building.name() == Some("Teatro Amintore Galli"))
        .expect("the theatre");
    let fountain = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Fountain(fountain) => Some(fountain),
            _ => None,
        })
        .expect("the fountain");
    // The whole square one way: from anywhere in it the crowns point at the
    // front of the theatre, and the files run along the longer side.
    let (outline, towards) = city
        .beds()
        .iter()
        .find_map(|bed| match bed {
            Bed::Turned { outline, towards } if outline.contains(fountain.centre()) => {
                Some((outline, *towards))
            }
            _ => None,
        })
        .expect("the way the square is laid");
    for square in city
        .areas()
        .iter()
        .filter(|area| area.name() == Some("Piazza Cavour"))
    {
        let corners = square.outline().points();
        assert!(corners.iter().all(|corner| outline.contains(*corner)));
        let axis = square.outline().oriented_box().axis;
        assert!(axis.dot(towards).abs() > 0.999, "{towards} along {axis}");
    }
    let to_the_theatre = (theatre.outline().centroid() - fountain.centre()).normalize();
    assert!(towards.dot(to_the_theatre) > 0.9, "{towards}");
    // Round the fountain one fan between each two bollards.
    let (centre, count, crown) = city
        .beds()
        .iter()
        .find_map(|bed| match *bed {
            Bed::Fans {
                centre,
                count,
                towards,
                ..
            } => Some((centre, count, towards)),
            _ => None,
        })
        .expect("the fans");
    let bollards = fountain.bollard_points();
    assert!(centre.distance(fountain.centre()) < 0.1);
    assert_eq!(usize::from(count), bollards.len());
    let nearest = bollards
        .iter()
        .map(|bollard| (*bollard - centre).normalize().dot(crown))
        .fold(-1.0, f32::max);
    let half = std::f32::consts::PI / f32::from(count);
    assert!((nearest - half.cos()).abs() < 2e-3, "{nearest}");
    // Mortar at the foot of the bollards where a photograph shows it.
    let mended = city
        .beds()
        .iter()
        .filter(|bed| {
            matches!(bed, Bed::Pointed { outline }
                if bollards.iter().any(|bollard| outline.contains(*bollard)))
        })
        .count();
    assert_eq!(mended, 4);
}

/// How high one stands at a point of the plan: on the ground, or on the
/// highest of the steps, terraces and floors of these buildings there.
fn standing_at(city: &City, solid: &[(rimini_domain::shape::Polygon, f32)], point: Vec2) -> f32 {
    solid
        .iter()
        .filter(|(plan, _)| plan.contains(point))
        .map(|(_, top)| *top)
        .fold(city.ground(point), f32::max)
}

#[test]
fn the_podesta_the_wing_beside_it_and_the_arengo_stand_on_one_terrace() {
    use rimini_domain::front::TreadKind;
    use rimini_domain::shape::Polygon;

    let city = &rimini().city;
    let named = |name: &str| {
        let mut all = city.buildings().iter();
        all.find(|building| building.name() == Some(name))
            .expect(name)
    };
    let (podesta, arengo) = (named("Palazzo del Podestà"), named("Palazzo dell'Arengo"));
    let front = podesta.front().expect("its front on the square");
    let wing = city
        .building_at(front.at(front.length() + 1.3, 1.0))
        .expect("the wing between the two palaces");
    let door = wing.front().expect("its door");
    // Their floors are at one height, that of the terrace; the door of the
    // wing two metres over it.
    let floor = |building: &Building| {
        level(city.terrain(), building) + building.front().map_or(0.0, ArcadeFront::floor)
    };
    assert!((floor(podesta) - floor(arengo)).abs() < 0.02);
    assert!((floor(wing) - floor(arengo) - 2.0).abs() < 0.02);
    let mut solid = Vec::new();
    let mut terraces = 0;
    for building in [podesta, wing, arengo] {
        let stands = level(city.terrain(), building);
        let its_front = building.front().expect("a front");
        for tread in its_front.treads(&|point| city.ground(point) - stands) {
            terraces += usize::from(tread.kind == TreadKind::Terrace);
            let plan = Polygon::new(tread.plan).expect("a level piece of stone");
            solid.push((plan, stands + tread.top));
        }
    }
    // One terrace: its straight part and the four pieces of its round end.
    assert_eq!(terraces, 5);
    let at = |x: f32, z: f32| standing_at(city, &solid, front.at(x, z));
    // From the square one climbs to it wherever one comes from, never by
    // more than a step, all along the three fronts.
    for along in 4..60_u8 {
        let x = f32::from(along) + 0.137;
        // (The stair of the wing stands on it: there only up to its edge.)
        let end = if (21.0..32.0).contains(&x) {
            -2.75
        } else {
            -0.3
        };
        let (mut here, mut z, mut climbed) = (at(x, -9.0), -9.0, 0.0);
        while z < end {
            let next = at(x, z);
            assert!(
                (-0.02..0.23).contains(&(next - here)),
                "{here} to {next} at {x}, {z}"
            );
            climbed += next - here;
            (here, z) = (next, z + 0.05);
        }
        assert!((0.6..1.3).contains(&climbed), "{climbed} m at {x}");
        assert!((here - floor(arengo)).abs() < 0.02, "{here} at {x}");
    }
    // It turns round before the corner: nothing in the way to the theatre.
    for z in [-0.1, -1.0, -3.0] {
        assert!((at(-0.3, z) - city.ground(front.at(-0.3, z))).abs() < 1e-3);
    }
    // Up either flight to the landing and then to the door.
    for way in [-1.0_f32, 1.0] {
        let (middle, depth) = (front.length() + door.length() * 0.5, -1.3);
        let (mut here, mut out) = (at(middle + way * 5.0, depth), 5.0);
        while out > 0.0 {
            let next = at(middle + way * out, depth);
            assert!((-0.01..0.2).contains(&(next - here)), "{here} to {next}");
            (here, out) = (next, out - 0.05);
        }
        let mut z = depth;
        while z < 1.5 {
            let next = at(middle, z);
            assert!((-0.01..0.2).contains(&(next - here)), "{here} to {next}");
            (here, z) = (next, z + 0.05);
        }
        assert!((here - floor(wing)).abs() < 0.01, "{here}");
    }
}

#[test]
fn the_podesta_is_closed_on_every_side_as_the_photographs_show_it() {
    let city = &rimini().city;
    let named = |name: &str| {
        let mut all = city.buildings().iter();
        all.find(|building| building.name() == Some(name))
            .expect(name)
    };
    let palace = named("Palazzo del Podestà");
    let front = palace.front().expect("its front on the square");
    // Three pointed arches 4.45 m wide, 6.75 m from one to the next, closed
    // by grates; the one in the middle is a gate.
    assert_eq!(front.bays(), 3);
    assert!(
        (front.radius() * 2.0 - 4.45).abs() < 0.03,
        "{}",
        front.radius()
    );
    assert!((front.spacing() - 6.75).abs() < 0.03, "{}", front.spacing());
    let gothic = front.gothic();
    assert_eq!(gothic.grate.and_then(|grate| grate.gate), Some(1));
    // Five windows that do not all stand over the arches.
    let seen = front.seen_on_the_front();
    assert_eq!((seen.arched.len(), seen.polifore.len()), (5, 0));
    // Thirteen merlons, the one in the middle wider and a metre higher.
    let places = front.merlon_places();
    assert_eq!((places.len(), places[6].high), (13, true));
    assert!((places[6].top - places[5].top - 1.1).abs() < 0.01);
    assert!((places[1].from - places[0].from - 1.87).abs() < 0.02);
    // The two flanks are gables, each as long as the wall; at the back one
    // window has been seen.
    let (mut gables, mut windows) = (0, 0);
    for (from, to) in palace.outline().edges() {
        let (along, long) = ((to - from).normalize_or_zero(), from.distance(to));
        if let Some((start, whole, rise)) = front.gable_along(from, along) {
            assert!(start.abs() < 0.05 && (whole - long).abs() < 0.05);
            assert!((rise - 2.7).abs() < 1e-3);
            gables += 1;
        } else if (from.midpoint(to) - front.from()).dot(front.towards()) < -1.0 {
            windows += front.openings_along(from, along, long).arched.len();
        }
    }
    assert_eq!((gables, windows), (2, 1));
    // The roof is behind them: lower than the parapet of the gables.
    let parapet = front.floor() + front.battlements().expect("its merlons").sill;
    assert!(
        (palace.eaves() - parapet).abs() < 0.01,
        "{} m",
        palace.eaves()
    );
    let ridge = palace.eaves() + palace.roof_height().expect("a pitched roof");
    assert!(ridge < parapet + 2.7, "{ridge} m");
    // Between it and the Arengo: a low wall with its door and, against the
    // garden, a higher body that nobody sees from the square.
    let across = front.length() + 1.3;
    let (low, high) = (
        city.building_at(front.at(across, 1.0)).expect("the wing"),
        city.building_at(front.at(across, 15.5))
            .expect("the body behind it"),
    );
    assert!(low.id() != high.id() && low.id() != palace.id());
    let door = low.front().expect("its door");
    assert!(
        (door.radius() * 2.0 - 1.87).abs() < 0.03,
        "{}",
        door.radius()
    );
    assert_eq!(door.merlon_places().len(), 1);
    assert!((low.eaves() - 9.2).abs() < 0.05, "{} m", low.eaves());
    assert!((high.eaves() - 13.05).abs() < 0.05, "{} m", high.eaves());
    assert!(high.front().is_some_and(ArcadeFront::is_walled));
}

#[test]
fn the_head_of_the_bridge_towards_the_corso_has_no_trees_on_its_crossing() {
    use rimini_domain::geo::LatLon;
    use rimini_domain::lot::Feature;
    use rimini_domain::seen::{OpeningKind, Side};

    let city = &rimini().city;
    let at = |latitude, longitude| {
        let place = LatLon::new(latitude, longitude).expect("on Earth");
        city.projection().to_plan(place)
    };
    let trees_near = |place: Vec2, reach: f32| {
        city.props()
            .iter()
            .filter(|prop| matches!(prop.kind, PropKind::Tree(_)))
            .filter(|prop| prop.at.distance(place) < reach)
            .count()
    };
    // Nobody ever saw a tree on the crossing, nor on the pavement over the
    // river at the bend; the pine by via dei Cavalieri is there.
    assert_eq!(trees_near(at(44.06331, 12.56421), 14.0), 0);
    assert_eq!(trees_near(at(44.06315, 12.56389), 9.0), 0);
    assert_eq!(trees_near(at(44.06417, 12.56583), 3.0), 1);
    // The house across the Corso from the yellow one is a gable end, with
    // no shop windows: its front goes up to a ridge that runs away from it.
    let gable = city
        .buildings()
        .iter()
        .find(|building| building.covers(at(44.06311, 12.56414)))
        .expect("the house on the corner");
    let (lot, walls) = gable.seen().expect("somebody described it");
    assert_eq!(lot.look().gable, Feature::Present);
    let front = walls.on(Side::Front);
    assert_eq!(front.len(), 1);
    assert_eq!(front[0].kind, OpeningKind::Window);
    assert!((gable.eaves() - 7.9).abs() < 0.01);
}

#[test]
fn the_pieces_a_passage_leaves_of_a_building_know_they_are_one() {
    let import = rimini();
    let over: Vec<&Building> = import
        .city
        .buildings()
        .iter()
        .filter(|building| building.base() > 0.0)
        .filter(|building| !stands_on_another(&import.city, building))
        .collect();
    assert!(over.len() > 10, "{} rooms over a passage", over.len());
    // Whatever stands over a passage looks like the wall beside it: the two
    // are pieces of one building. (A few houses are no wider than the lane
    // they stand over: those have nothing beside.)
    let beside = over
        .iter()
        .filter(|room| {
            let whole = room.part_of().expect("a piece of something").id();
            let pieces = import.city.buildings().iter();
            pieces.filter(|piece| piece.look_id() == whole).count() > 1
        })
        .count();
    assert!(beside * 4 > over.len() * 3, "{beside} of {}", over.len());
}

#[test]
fn the_street_along_the_river_has_its_houses_as_the_photographs_show_them() {
    use rimini_domain::seen::{Grate, Leaves, OpeningKind, OpeningSpec, Side};

    let import = rimini();
    assert_eq!(import.report.houses.1, 0, "{:?}", import.report.left_out);
    let city = &import.city;
    let at = |east: f32, north: f32| {
        city.building_at(Vec2::new(east, north))
            .unwrap_or_else(|| panic!("a house at {east}, {north}"))
    };
    let count = |openings: &[OpeningSpec], of: &dyn Fn(&OpeningSpec) -> bool| {
        openings.iter().filter(|opening| of(opening)).count()
    };

    // The yellow house: towards the river three axes on both floors, those
    // of the first under a hood; a grated window, the door, a shop below.
    // On the Corso one axis, and a shop. Its north-east side is blank.
    let (_, walls) = at(-265.0, 272.0).seen().expect("the yellow house");
    let river = walls.on(Side::Front);
    assert_eq!(count(river, &|o| o.kind == OpeningKind::Window), 6);
    assert_eq!(count(river, &|o| o.hooded), 3);
    assert_eq!(count(river, &|o| o.kind == OpeningKind::Shop), 1);
    let corso = walls.on(Side::Right);
    assert_eq!((corso.len(), count(corso, &|o| o.hooded)), (3, 0));
    assert_eq!(walls.on(Side::Left), []);

    // The house of white bricks, the best measured: two windows below and
    // one above, their blinds down, six metres of front.
    let white = at(-209.5, 305.5);
    let (lot, walls) = white.seen().expect("the white house");
    assert_eq!(white.finish(), WallFinish::Brick);
    assert!((lot.width() - 6.0).abs() < 0.2, "{}", lot.width());
    let front = walls.on(Side::Front);
    assert_eq!(count(front, &|o| o.leaves == Leaves::Blind), 3);

    // Between it and the next block the map has nothing: the cadastre and
    // the picture from the air have a house, with five wrought grates.
    let (_, walls) = at(-219.0, 299.5).seen().expect("the house of the grates");
    let front = walls.on(Side::Front);
    assert_eq!(count(front, &|o| o.grate == Grate::Crested), 5);
    assert_eq!(front.len(), 10);

    // The low houses along the street, one after the other, each lower
    // than the yellow one and with its own windows.
    for (east, north, windows, eaves) in [
        (-255.0, 278.0, 7, 5.7),
        (-243.0, 286.0, 6, 5.6),
        (-233.0, 292.0, 3, 4.0),
        (-226.0, 296.0, 2, 4.05),
    ] {
        let house = at(east, north);
        let (_, walls) = house.seen().expect("a house somebody measured");
        let seen = count(walls.on(Side::Front), &|o| o.kind == OpeningKind::Window);
        assert_eq!(seen, windows, "at {east}, {north}");
        assert!((house.eaves() - eaves).abs() < 1e-3);
    }

    // The red house at the corner of via dei Cavalieri.
    let red = at(-141.0, 362.0);
    let (_, walls) = red.seen().expect("the red house");
    assert_eq!(walls.on(Side::Front).len(), 6);
    assert_eq!(
        count(walls.on(Side::Front), &|o| o.leaves == Leaves::Closed),
        3
    );
    // Houses measured from the street stand on it, though the ground behind
    // them is lower: the street is where their front begins.
    for house in [white, red] {
        let lot = house.lot().expect("a front");
        let street = city.ground(lot.from().midpoint(lot.to()) - lot.inwards());
        let stands = level(city.terrain(), house);
        assert!((street - stands).abs() < 0.25, "{stands} on {street}");
    }
}

#[test]
fn one_walks_between_the_houses_and_the_parapet_and_between_the_parapet_and_the_railing() {
    let import = rimini();
    assert!(import.report.drawn.0 >= 1 && import.report.drawn.1 >= 12);
    let city = &import.city;
    // Every metre of a way along these places is free for a body.
    let walked = |way: &[(f32, f32)]| {
        for pair in way.windows(2) {
            let (from, to) = (Vec2::from(pair[0]), Vec2::from(pair[1]));
            let steps = from.distance(to).ceil();
            for step in 0..=steps as u8 {
                let point = from.lerp(to, f32::from(step) / steps);
                assert!(city.is_free(point, BODY_RADIUS), "{point} is not free");
            }
        }
    };
    // From the head of the Corso down the street to via dei Cavalieri.
    walked(&[
        (-275.0, 275.7),
        (-264.2, 280.8),
        (-250.8, 287.6),
        (-218.3, 305.8),
        (-214.2, 310.0),
        (-182.4, 340.1),
        (-177.7, 345.3),
        (-148.6, 363.2),
        (-137.3, 371.7),
    ]);
    // From the same place through the gap between the two parapets, along
    // the boardwalk between parapet and railing, out on the little square.
    walked(&[
        (-275.0, 277.5),
        (-267.2, 283.2),
        (-266.3, 284.6),
        (-252.7, 291.2),
        (-220.8, 309.1),
        (-217.1, 312.9),
        (-185.3, 343.0),
        (-180.2, 348.4),
        (-154.0, 364.8),
        (-150.2, 367.0),
        (-147.0, 368.0),
    ]);
    // The parapet stops who walks into it from the street, at its face, and
    // it is as high as one sits on.
    let parapet = city
        .barriers()
        .iter()
        .filter(|barrier| barrier.make().is_some())
        .find(|barrier| (barrier.height() - 1.2).abs() < 1e-3)
        .expect("the parapet along the river");
    assert!((parapet.thickness() - 0.8).abs() < 1e-3);
    let middle = Vec2::new(-200.0, 326.7);
    assert!(!city.is_free(middle, BODY_RADIUS));
}

/// Walks straight from a point of the plan towards another for some
/// seconds, checking at every step that no rise is higher than a leg
/// lifts, and returns the walker where it got to.
fn walked(city: &City, from: Vec2, towards: Vec2, seconds: u32) -> rimini_domain::walk::Walker {
    use rimini_domain::math::yaw_towards;
    use rimini_domain::units::{Axis, TICK_RATE};
    use rimini_domain::walk::{STEP_RISE, WalkInput, Walker};

    let mut walker = Walker::standing_at(from, 0.0);
    walker.place(city, from, yaw_towards(towards));
    assert!(walker.position().distance(from) < 0.05, "{from} is taken");
    let ahead = WalkInput {
        forward: Axis::clamped(1.0),
        ..WalkInput::default()
    };
    let mut feet = walker.feet();
    for _ in 0..seconds * TICK_RATE {
        walker.step(city, &ahead);
        let rise = walker.feet() - feet;
        assert!(
            rise <= STEP_RISE,
            "a rise of {rise} at {}",
            walker.position()
        );
        feet = walker.feet();
    }
    walker
}

#[test]
fn one_walks_wherever_piazza_cavour_is_drawn_open() {
    let city = &rimini().city;
    let named = |name: &str| {
        city.buildings()
            .iter()
            .find(|building| building.name() == Some(name))
            .unwrap_or_else(|| panic!("no {name}"))
    };
    for name in ["Palazzo Garampi", "Palazzo dell'Arengo"] {
        let palace = named(name);
        let front = palace.front().expect("its front on the square");
        let floor = level(city.terrain(), palace) + palace.base() + front.floor();
        let raised = front.raised();
        for (bay, axis) in front.axes().enumerate() {
            // From the square straight in, through every arch, as far as the
            // wall at the back of the portico.
            let walker = walked(city, front.at(axis, -8.0), -front.towards(), 9);
            let behind = (walker.position() - front.from()).dot(-front.towards());
            // The arch at the corner of the Corso opens on the arm of the
            // portico there: one goes on along it and out at its far end.
            if !(raised.0..raised.1).contains(&axis) {
                assert!(
                    behind > front.depth() + 5.0,
                    "{name}, arch {bay}: {behind} m in"
                );
                continue;
            }
            assert!(
                (behind - (front.depth() - BODY_RADIUS)).abs() < 0.35,
                "{name}, arch {bay}: {behind} m in"
            );
            assert!((walker.ground() - floor).abs() < 1e-3, "{name}, arch {bay}");
        }
        // Straight at a pier between two arches one stops before it.
        let axes: Vec<f32> = front.axes().collect();
        let pier = f32::midpoint(axes[1], axes[2]);
        let walker = walked(city, front.at(pier, -8.0), -front.towards(), 9);
        let behind = (walker.position() - front.from()).dot(-front.towards());
        assert!(behind < -0.4, "{name}: {behind}, through a pier");
        // Under the portico one can be put down; in the hall behind it, not.
        assert!(city.is_free(front.at(axes[2], 3.0), BODY_RADIUS), "{name}");
        assert!(!city.is_free(front.at(axes[2], front.depth() + 2.0), BODY_RADIUS));
    }
    // Around the corner of Garampi: along the arm on the Corso and out of
    // the arch at its far end.
    let front = named("Palazzo Garampi").front().expect("its front");
    let hand = rimini_domain::front::Hand::Right;
    let (_, length) = front.flank(hand).expect("the flank on the Corso");
    let middle = f32::midpoint(front.thick(), front.depth());
    let walker = walked(
        city,
        front.beside(hand, middle, middle),
        -front.towards(),
        8,
    );
    let along = (walker.position() - front.from()).dot(-front.towards());
    assert!(along > length, "{along} of {length} m");
    // The stair of the Arengo: from the terrace to the landing at the
    // corner, then along the flank to the door of the tower, 7.2 m up.
    let arengo = named("Palazzo dell'Arengo");
    let front = arengo.front().expect("its front");
    let floor = level(city.terrain(), arengo) + front.floor();
    let foot = front.at(front.length() - 4.6, -1.2);
    let landing = walked(city, foot, front.along(), 4);
    assert!(
        (landing.ground() - floor - 1.5).abs() < 0.01,
        "{}",
        landing.ground() - floor
    );
    let top = walked(city, landing.position(), -front.towards(), 9);
    assert!(
        (top.ground() - floor - 7.2).abs() < 0.02,
        "{}",
        top.ground() - floor
    );
    // The theatre: up its steps, between its columns, to the doors, through
    // every arch.
    let theatre = city
        .buildings()
        .iter()
        .find_map(Building::playhouse)
        .expect("the theatre");
    let measures = theatre.measures();
    for axis in theatre.axes() {
        let walker = walked(city, theatre.at(axis, -6.0), -measures.towards, 8);
        let depth = (walker.position() - measures.foot).dot(-measures.towards);
        assert!(
            (depth - (measures.facade.back - BODY_RADIUS)).abs() < 0.01,
            "{depth} m in"
        );
    }
    // Nobody stands in a column, nor in the pier behind it. (Walking
    // straight at a column one slides around it: it is round.)
    let facade = &measures.facade;
    for column in theatre.columns().skip(1).take(4) {
        for depth in [0.1, facade.lower.diameter * 0.5, facade.wall + 0.4] {
            let at = theatre.at(column, depth);
            assert!(!city.is_free(at, BODY_RADIUS), "{depth} m in");
        }
    }
}

#[test]
fn one_crosses_the_bridge_of_tiberius_on_its_roadway_and_on_its_walkways() {
    let city = &rimini().city;
    let bridge = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Bridge(bridge) if bridge.survey().is_some() => Some(bridge),
            _ => None,
        })
        .expect("the bridge of Tiberius");
    let along = (bridge.to() - bridge.from()).normalize();
    let across = Vec2::new(-along.y, along.x);
    let walk = bridge
        .survey()
        .and_then(rimini_domain::bridge::BridgeSurvey::sidewalk)
        .expect("its walkways");
    let length = bridge.from().distance(bridge.to());
    for side in [0.0, 1.0, -1.0] {
        // In the middle, and on the two walkways if there is room for a body.
        let aside = across * side * (bridge.width() * 0.5 - walk.width.max(0.7) * 0.5);
        let walker = walked(city, bridge.from() + along + aside, along, 60);
        let gone = (walker.position() - bridge.from()).dot(along);
        assert!(gone > length, "{side}: {gone} of {length} m");
    }
    // Towards the river the parapet stops, at its inner face.
    let middle = bridge.from().midpoint(bridge.to());
    let walker = walked(city, middle, across, 6);
    let off = (walker.position() - middle).dot(across);
    assert!(
        (off - (bridge.width() * 0.5 - BODY_RADIUS)).abs() < 0.01,
        "{off}"
    );
}

#[test]
fn the_corso_is_laid_herringbone_between_two_bands_of_cubes() {
    use rimini_domain::city::{Paving, Street};
    use rimini_domain::inlay::Stone;
    use rimini_domain::strip::Make;

    let import = rimini();
    let city = &import.city;
    // Eight stretches measured, via Bastioni, the three of viale San Gottardo
    // (asphalt from wall to wall), the four of the side streets of piazza Tre
    // Martiri (one stone from wall to wall), the twenty-one of the Borgo and
    // via San Giuliano beside it; no description is wrong.
    assert_eq!(import.report.sections, (38, 0));
    let corso: Vec<&Street> = city
        .streets()
        .iter()
        .filter(|street| street.name() == Some("Corso d'Augusto"))
        .collect();
    // From piazza Cavour to largo Giulio Cesare: seven stretches of
    // flagstones 3.9 m wide, also where the map says cubes.
    let flagstones: Vec<&&Street> = corso
        .iter()
        .filter(|street| street.paving() == Paving::Flagstone)
        .collect();
    assert_eq!(flagstones.len(), 7);
    for street in &flagstones {
        assert!((street.width() - 3.9).abs() < 1e-3);
        // On each side a course of long stones, then the band of cubes,
        // its middle 2.6 m from the axis: where the picture has it.
        let strips: Vec<_> = street.beside().expect("its sides").strips().collect();
        assert_eq!(strips[0].0.make(), Make::Course(Stone::Grey));
        assert_eq!(strips[1].0.make(), Make::Paved(Paving::Cubes));
        let middle = street.width() * 0.5 + strips[0].1.midpoint(strips[1].1);
        assert!((middle - 2.6).abs() < 0.02, "{middle}");
    }
    // Before piazza Tre Martiri and just after it one walks on sawn slabs;
    // towards the arch on cubes, beyond a second course of stones.
    let beyond = |rest: Paving, strips: usize| {
        let is = |street: &&&&Street| {
            let beside = street.beside().expect("its sides");
            beside.rest() == Some(rest) && beside.strips().count() == strips
        };
        flagstones.iter().filter(is).count()
    };
    assert_eq!(
        (beyond(Paving::SawnSlabs, 2), beyond(Paving::Cubes, 3)),
        (4, 3)
    );
    // Drawn where it was measured, each stretch still begins where another
    // ends (but for the ends on the two squares and on largo Giulio Cesare).
    let ends = |street: &Street| {
        let line = street.line().points();
        [line[0], line[line.len() - 1]]
    };
    let alone = flagstones
        .iter()
        .flat_map(|street| ends(street).map(|end| (street.id(), end)))
        .filter(|(id, end)| {
            !flagstones
                .iter()
                .filter(|other| other.id() != *id)
                .any(|other| ends(other).iter().any(|its| its.distance(*end) < 0.05))
        })
        .count();
    assert_eq!(alone, 4);
    // Towards the bridge: cubes as dark as those of piazza Cavour, with the
    // white line and the crossing somebody saw from the air, then slabs.
    let cubes = corso
        .iter()
        .filter(|street| street.paving() == Paving::Cubes && street.tone().is_some())
        .count();
    assert_eq!(cubes, 2);
    let by_the_bridge = corso
        .iter()
        .find(|street| street.paving() == Paving::SawnSlabs)
        .expect("the stretch by the bridge");
    assert!(by_the_bridge.line().distance_to(Vec2::new(-275.0, 269.7)) < 1.0);
    let crossing = Vec2::new(-228.0, 201.6);
    let stripes = city.inlays().iter().filter(|inlay| {
        matches!(inlay, Inlay::Stripe { width, stone: Stone::Paint, .. } if *width > 0.4)
            && inlay.middle().distance(crossing) < 3.0
    });
    assert_eq!(stripes.count(), 4);
}

#[test]
fn the_head_of_the_bridge_is_paved_as_it_was_seen_from_the_street() {
    use rimini_domain::bed::Bed;
    use rimini_domain::city::{Paving, RoadMarkKind, Street};
    use rimini_domain::cover::Cover;
    use rimini_domain::inlay::Stone;
    use rimini_domain::strip::Beside;

    let city = &rimini().city;
    let square_at = |x: f32, y: f32| {
        let at = Vec2::new(x, y);
        city.areas()
            .iter()
            .filter(|area| area.covers(at))
            .find_map(|area| match area.kind() {
                AreaKind::Square(paving) => Some((paving, area.tone().is_some())),
                _ => None,
            })
    };
    // Grey slabs from the bridge to the Corso, pale cubes on the pavements.
    for (x, y) in [(-284.0, 282.0), (-280.0, 276.0), (-276.0, 272.0)] {
        assert_eq!(square_at(x, y), Some((Paving::SawnSlabs, true)), "{x}, {y}");
    }
    for (x, y) in [(-274.0, 281.5), (-271.5, 272.5), (-288.0, 278.0)] {
        assert_eq!(square_at(x, y), Some((Paving::Cubes, true)), "{x}, {y}");
    }
    // The slabs lie two ways: like the bridge, and turned by 42 degrees.
    let way = |x: f32, y: f32| {
        city.beds().iter().find_map(|bed| match bed {
            Bed::Turned { outline, towards } if outline.contains(Vec2::new(x, y)) => Some(*towards),
            _ => None,
        })
    };
    let (east, west) = (way(-276.0, 274.0), way(-283.0, 275.0));
    let turn = east.expect("one way").dot(west.expect("the other"));
    assert!((turn - 42.0_f32.to_radians().cos()).abs() < 1e-3, "{turn}");
    // Via Bastioni: asphalt from wall to wall, its crossing drawn stripe by
    // stripe (four of them) and not a second time from the map.
    let bastioni: Vec<&Street> = city
        .streets()
        .iter()
        .filter(|street| street.name() == Some("Via Bastioni Settentrionali"))
        .collect();
    let bare = |street: &&&Street| {
        street.is_carriageway() && street.beside().and_then(Beside::rest) == Some(Paving::Asphalt)
    };
    let by_the_river = bastioni.iter().find(bare).expect("the road by the river");
    let entrance = Vec2::new(-272.6, 277.2);
    assert!(by_the_river.line().distance_to(entrance) < 0.5);
    let near = |at: Vec2| at.distance(entrance) < 3.0;
    let stripes = city.inlays().iter().filter(|inlay| {
        matches!(inlay, Inlay::Stripe { width, stone: Stone::Paint, .. } if *width > 0.4)
            && near(inlay.middle())
    });
    assert_eq!(stripes.count(), 4);
    assert!(
        !city
            .marks()
            .iter()
            .any(|mark| mark.kind() == RoadMarkKind::Crossing && near(mark.at()))
    );
    // The irons somebody measured: the grates of the Corso, a round lid by
    // the fountain, those here and at the next crossing, ten grates and a
    // lid in piazza Tre Martiri, two grates in the Borgo, one of each by the
    // posts before the Arch of Augustus.
    let grates = city
        .covers()
        .iter()
        .filter(|cover| matches!(cover, Cover::Grate { .. }))
        .count();
    assert_eq!((grates, city.covers().len() - grates), (41, 12));
    let fountain = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Fountain(fountain) => Some(fountain.centre()),
            _ => None,
        })
        .expect("the fountain");
    assert!(city.covers().iter().any(|cover| {
        matches!(cover, Cover::Round { diameter, .. } if (*diameter - 0.6).abs() < 1e-3)
            && (cover.centre().distance(fountain) - 4.0).abs() < 0.2
    }));
    // The boardwalk is of boards, and across the river the bank is of brick.
    assert!(city.streets().iter().any(|street| {
        street.paving() == Paving::Planks
            && street.line().distance_to(Vec2::new(-200.0, 329.0)) < 1.0
    }));
    let across = Vec2::new(-150.0, 429.0);
    let bank = city.banks().iter().find(|bank| bank.holds(across));
    assert_eq!(
        bank.map(rimini_domain::bank::Bank::masonry),
        Some(Masonry::Brick)
    );
}

/// A place at the station: metres along its building from the corner towards
/// Bologna, and metres from its wall on the tracks towards the sea.
fn at_the_station(along: f32, out: f32) -> Vec2 {
    let bearing = 122.3_f32.to_radians();
    let (way, sea) = (
        Vec2::new(bearing.sin(), bearing.cos()),
        Vec2::new(-bearing.cos(), bearing.sin()),
    );
    Vec2::new(377.4, 434.3) + way * along + sea * out
}

#[test]
fn the_railway_has_its_tracks_and_platforms_as_high_as_they_were_seen() {
    use rimini_domain::railway::{Platform, Use};

    let import = rimini();
    let city = &import.city;
    // Seventy-five lines of rail on the map; three are on the bridge over
    // the harbour, which nobody built yet.
    assert_eq!(import.report.railway, [72, 6, 6, 3]);
    let over_the_water = Vec2::new(113.0, 651.0);
    assert!(
        city.tracks()
            .iter()
            .all(|track| track.line().distance_to(over_the_water) > 20.0)
    );
    let laid: f32 = city
        .tracks()
        .iter()
        .map(|track| track.line().length())
        .sum();
    assert!(laid > 12_000.0, "{laid} m of track");

    // As high above the sea as the survey says: the new platforms at 3.45
    // (and the first island under its roof, which nobody sees from the air),
    // the one at the building thirty centimetres lower, the tracks at 2.7.
    let stands = |along, out| city.standing(at_the_station(along, out)).height();
    for (along, out, height) in [
        (80.0, 36.0, 3.44),
        (240.0, 36.0, 3.48),
        (80.0, 50.0, 3.43),
        (90.0, 19.0, 3.47),
        (200.0, 23.0, 3.47),
        (150.0, 2.0, 3.17),
        (30.0, 6.0, 3.17),
        (-20.0, 25.0, 3.15),
        (60.0, 11.5, 2.7),
        (220.0, 29.0, 2.7),
        (100.0, 43.0, 2.7),
    ] {
        let found = stands(along, out);
        assert!((found - height).abs() < 0.07, "{along}, {out}: {found}");
    }
    // One of them is the way across the tracks beyond the station.
    let across = |platform: &&Platform| {
        platform.used() == Use::Crossing && platform.outline().contains(at_the_station(-26.5, 45.0))
    };
    assert_eq!(city.platforms().iter().filter(across).count(), 1);
    // The two long roofs stand on a row of piers down their middle.
    let long = city
        .buildings()
        .iter()
        .filter_map(Building::canopy)
        .filter(|canopy| canopy.feet().len() > 50);
    let feet: Vec<Vec2> = long.flat_map(|canopy| canopy.feet().to_vec()).collect();
    assert_eq!(feet.len(), 124);
    assert!(feet.iter().all(|foot| !city.is_free(*foot, BODY_RADIUS)));
}

#[test]
fn one_walks_from_the_square_to_the_platforms_and_over_the_tracks() {
    let city = &rimini().city;
    // Straight on from place to place, ten centimetres at a time: nothing in
    // the way, and never a step up higher than a leg lifts (down, a little more).
    let walks = |from: (f32, f32), to: (f32, f32), feet: f32| {
        let (from, to) = (at_the_station(from.0, from.1), at_the_station(to.0, to.1));
        let steps = (from.distance(to) / 0.1).ceil();
        (0..=steps as usize).try_fold(feet, |feet, step| {
            let at = from.lerp(to, step as f32 / steps);
            let next = city.support(at, feet).height();
            let above = next - city.ground(at);
            // What pushes on (the edge one just stepped off) is not in the way.
            let pushed = city.push_out(at, BODY_RADIUS, above) - at;
            let free = pushed.length() < 0.02 || pushed.dot(to - from) > 0.0;
            (free && next <= feet + 0.3 && next >= feet - 0.4).then_some(next)
        })
    };
    let ground = |along, out| city.ground(at_the_station(along, out));
    // From the square through the passage in the building onto platform 1.
    let first = walks((68.6, -17.0), (68.3, 3.0), ground(68.6, -17.0)).expect("the passage");
    assert!((first - 3.17).abs() < 0.05, "{first}");
    // Along it under the roof, between the wall and the piers.
    let end = walks((68.3, 2.5), (-26.5, 2.5), first).expect("platform 1");
    // Over the first tracks to the island, and along it past its ramp.
    let island = walks((-26.5, 2.5), (-26.5, 24.0), end).expect("the way across");
    let far = walks((-26.5, 24.0), (4.0, 22.5), island).expect("the ramp");
    let under = walks((4.0, 22.5), (150.0, 19.0), far).expect("the island");
    assert!((under - 3.47).abs() < 0.05, "{under}");
    // From there to the tracks it is a jump down, and no walk back up.
    let edge = city.support(at_the_station(150.0, 14.0), under).height();
    assert!((0.65..0.85).contains(&(under - edge)), "{under} to {edge}");
    assert_eq!(walks((150.0, 13.0), (150.0, 18.0), edge), None);
}

#[test]
fn the_square_of_the_station_and_what_stands_around_it_are_as_they_were_seen() {
    use rimini_domain::canopy::Make;
    use rimini_domain::city::Paving;
    use rimini_domain::inlay::Stone;
    use rimini_domain::seen::Side;

    let import = rimini();
    let city = &import.city;
    // What lies on the ground, place by place: the smallest outline there
    // is the most precise one (not the whole of Piazza Don Oreste Benzi,
    // which the map draws over part of it).
    let ground = |along: f32, out: f32| {
        let at = at_the_station(along, out);
        city.areas()
            .iter()
            .filter(|area| area.name().is_none() && area.covers(at))
            .min_by(|a, b| a.outline().area().total_cmp(&b.outline().area()))
            .map(Area::kind)
    };
    for (along, out, kind) in [
        (150.0, -23.0, AreaKind::Square(Paving::SawnSlabs)),
        (240.0, -26.0, AreaKind::Square(Paving::SawnSlabs)),
        (169.0, -27.0, AreaKind::Square(Paving::Cubes)),
        (182.0, -42.0, AreaKind::Green),
        (145.0, -42.0, AreaKind::Green),
        (135.0, -45.0, AreaKind::Square(Paving::Asphalt)),
        (225.0, -45.0, AreaKind::Square(Paving::Asphalt)),
        (30.0, -39.3, AreaKind::Square(Paving::Slabs)),
        (30.0, -46.0, AreaKind::Square(Paving::Asphalt)),
    ] {
        assert_eq!(ground(along, out), Some(kind), "{along}, {out}");
    }
    let near = |inlay: &&Inlay| inlay.middle().distance(at_the_station(150.0, -40.0)) < 90.0;
    let drawn = |stone: Stone| {
        let with = |inlay: &&Inlay| inlay.stone() == stone;
        city.inlays().iter().filter(near).filter(with).count()
    };
    assert_eq!(drawn(Stone::Dark), 8);
    assert!(drawn(Stone::Pale) > 60 && drawn(Stone::Paint) > 40);
    // The jets in the paving are not a fountain one walks around.
    let jets = at_the_station(165.0, -54.0);
    assert!(city.is_free(jets, BODY_RADIUS));

    // From the pavement one steps up to where the buses of the Metromare
    // stop, under a roof on steel posts along its back.
    let road = city.ground(at_the_station(275.0, -40.5));
    for (out, up) in [(-36.0, 0.34), (-44.2, 0.22)] {
        let stands = city.standing(at_the_station(275.0, out)).height() - road;
        assert!((stands - up).abs() < 0.1, "{out}: {stands}");
    }
    let posts: Vec<usize> = city
        .buildings()
        .iter()
        .filter_map(Building::canopy)
        .filter(|canopy| canopy.make() == Make::Steel)
        .map(|canopy| canopy.feet().len())
        .collect();
    assert_eq!(posts, [19, 41]);

    // The buildings somebody photographed, opening by opening; as high as
    // the survey says, which nobody touched.
    let house = |along: f32, out: f32| {
        let at = at_the_station(along, out);
        city.buildings()
            .iter()
            .find(|building| building.outline().contains(at))
            .expect("a building")
    };
    for (along, out, front, left, balconies, eaves) in [
        (130.0, -70.0, 68, 19, 6, 26.3),
        (128.0, -100.0, 23, 0, 4, 17.4),
        (-108.0, 115.0, 234, 78, 0, 100.4),
        (-86.0, 100.0, 5, 0, 3, 16.9),
        (200.0, -107.0, 1, 0, 0, 7.3),
    ] {
        let building = house(along, out);
        let (_, seen) = building.seen().expect("its walls were seen");
        assert_eq!(seen.on(Side::Front).len(), front, "{along}, {out}");
        assert_eq!(seen.on(Side::Left).len(), left, "{along}, {out}");
        let hung = seen.balconies(Side::Front).count() + seen.balconies(Side::Left).count();
        assert_eq!(hung, balconies, "{along}, {out}");
        let high = building.eaves() - building.base();
        assert!((high - eaves).abs() < 0.15, "{along}, {out}: {high}");
    }
    // One walks under the eaves of the old warehouse, along its wall.
    assert!(city.is_free(at_the_station(205.0, -100.5), BODY_RADIUS));
    assert!(!city.is_free(at_the_station(205.0, -103.0), BODY_RADIUS));
}

/// A length as it is written in the corrections: a number, or a text.
fn metres(value: &serde_json::Value) -> Option<f32> {
    value
        .as_f64()
        .or_else(|| value.as_str()?.trim().parse().ok())
        .map(|metres| metres as f32)
}

#[test]
fn eaves_measured_by_hand_win_over_what_was_seen_from_the_air() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/osm");
    let import =
        rimini_osm::read_file(&folder.join("centro-storico.osm.json.gz")).expect("the snapshot");
    let city = &import.city;
    let written: serde_json::Value = serde_json::from_slice(
        &std::fs::read(folder.join("correzioni.json")).expect("the corrections"),
    )
    .expect("json");
    let plan = |place: &serde_json::Value| {
        let place = LatLon::new(place[0].as_f64()?, place[1].as_f64()?).ok()?;
        Some(city.projection().to_plan(place))
    };
    // Every house of a block with its gutter measured has that gutter, to
    // the centimetre, though the survey saw something else over most of them.
    let mut looked_at = 0;
    let houses = written
        .as_object()
        .expect("an object")
        .values()
        .filter_map(|element| element.get("case")?.as_array())
        .flatten();
    for house in houses {
        let (Some(eaves), Some(from), Some(to)) = (
            house.get("gronda").and_then(metres),
            plan(&house["da"]),
            plan(&house["a"]),
        ) else {
            continue;
        };
        let inward = (to - from).normalize().perp() * 1.2;
        let stands = [inward, -inward].iter().any(|inward| {
            // One can stand over another: a wall set back behind a terrace.
            let place = (from + to) * 0.5 + *inward;
            let here = Aabb {
                min: place,
                max: place,
            };
            city.buildings_in(here)
                .iter()
                .filter(|house| house.covers(place))
                .any(|house| (house.eaves() - eaves).abs() < 0.011)
        });
        assert!(stands, "no gutter at {eaves} m: {house}");
        looked_at += 1;
    }
    assert!(looked_at >= 15, "{looked_at}");
    // So has a palace that is a whole element of the map: 15.8 m on the
    // photograph, where the survey alone would put them at 16.5.
    let palace = city
        .building_at(Vec2::new(208.4, -355.4))
        .expect("the palace on the corso");
    assert!((palace.eaves() - 15.8).abs() < 1e-3, "{}", palace.eaves());
}

#[test]
fn the_blocks_are_houses_and_not_bundles_of_strips() {
    let import = rimini();
    // Most of what the survey measured is put where it was measured.
    let report = &import.report;
    assert!(report.settled > 3000, "{}", report.settled);
    assert!(report.as_their_neighbours < 60 && report.yards < 60);
    // A body cut out of a block used to come in strips as wide as a cell of
    // the survey: one building in four was narrower than two metres.
    let narrow = |building: &&Building| {
        let around: f32 = building.outline().edges().map(|(a, b)| a.distance(b)).sum();
        building.outline().area() * 2.0 / around < 2.0
    };
    let buildings = import.city.buildings();
    let strips = buildings.iter().filter(narrow).count();
    assert!(
        strips * 15 < buildings.len(),
        "{strips} of {}",
        buildings.len()
    );
    // The corner of piazza Cavour with corso d'Augusto: low houses, the
    // one on the corner with its terrace, and not a box of seven floors.
    let corner = import
        .city
        .building_at(Vec2::new(-76.0, 33.0))
        .expect("the houses on the corner");
    assert!(
        (11.0..17.5).contains(&corner.eaves()),
        "{} m",
        corner.eaves()
    );
    assert!(corner.outline().area() < 400.0);
}

#[test]
fn the_roofs_measured_from_the_air_lie_the_way_they_were_measured() {
    use rimini_domain::roof::RoofForm;
    let import = rimini();
    let city = &import.city;

    // Where the national laser flew nearly every other roof can be measured
    // (see `docs/DATI.md`): those that were are nearly all on a building. A
    // few were measured on a whole outline that is then cut into its bodies.
    let (believed, laid, refused) = import.report.roofs_measured;
    assert!(
        believed >= 1000 && laid * 100 >= believed * 97,
        "{}",
        import.report
    );
    // "Roofs" lower than a person: yards inside an outline.
    assert!(refused <= 10, "{}", import.report);
    let measured = city
        .buildings()
        .iter()
        .filter(|building| building.roof_survey().is_some())
        .count();
    assert!(measured >= 1000, "{measured} roofs");

    // Palazzo Valloni, behind piazza Cavour: one long ridge along the
    // palace, as the photograph from above shows. The coarse model saw two
    // slopes; the laser sees that they turn the corner at the ends too.
    let valloni = city
        .building_at(Vec2::new(-151.5, 75.1))
        .expect("palazzo Valloni");
    assert_eq!(valloni.name(), Some("Palazzo Valloni"));
    assert_eq!(valloni.roof(), Some(RoofShape::Hipped));
    match valloni.roof_survey().map(|survey| survey.form()) {
        Some(RoofForm::Hipped { pitch }) => assert!((0.28..0.36).contains(&pitch), "{pitch}"),
        other => panic!("palazzo Valloni has no measured slopes: {other:?}"),
    }
    // Its eaves are where the laser saw them.
    assert!((valloni.eaves() - 12.0).abs() < 0.2, "{}", valloni.eaves());

    // Towards the sea, where the laser survey of the coast arrives, a
    // house under its hipped roof, steeper than the usual one.
    let villa = city
        .building_at(Vec2::new(799.4, 701.7))
        .expect("the house by the sea");
    assert_eq!(villa.roof(), Some(RoofShape::Hipped));
    assert!(matches!(
        villa.roof_survey().map(|survey| survey.form()),
        Some(RoofForm::Hipped { pitch }) if (0.38..0.48).contains(&pitch)
    ));

    // What is written wins: palazzo Garampi keeps the hipped roof of its
    // correction, the Arengo its ridge behind the merlons.
    let garampi = city
        .building_at(Vec2::new(-119.0, 34.5))
        .expect("palazzo Garampi");
    assert_eq!(garampi.roof(), Some(RoofShape::Hipped));
    assert!(garampi.roof_survey().is_none());
}

#[test]
fn the_roofs_seen_on_the_picture_from_the_air_are_on_their_buildings() {
    let import = rimini();
    // All those that were written found the building they were seen on.
    assert!(import.report.roofs_by_eye >= 8, "{}", import.report);
    let reasons: Vec<_> = import.report.left_out.keys().collect();
    assert!(
        !reasons.iter().any(|reason| reason.contains("tetto visto")),
        "{reasons:?}"
    );
    // The old fish market was the ninth: since it was measured on photographs
    // its roof is said with its walls (see `one_walks_through_the_old_fish_market`).
}

#[test]
fn hedges_and_shrubs_are_as_measured_and_the_station_has_its_planes() {
    use rimini_domain::city::BarrierKind;
    use rimini_domain::shrubs::{ShrubHabit, Shrubs};
    use rimini_domain::tree::TreeForm;

    let city = &rimini().city;
    // The long hedge on the lawn south west of the Arch: where it was seen
    // from the air. It is higher than the waist: one sinks into its leaves
    // and there it stops.
    let middle = Vec2::new(255.0, -451.8);
    let hedge = city
        .barriers()
        .iter()
        .filter(|barrier| barrier.kind() == BarrierKind::Hedge)
        .find(|barrier| barrier.line().distance_to(middle) < 0.5)
        .expect("the hedge");
    assert!((hedge.thickness() - 1.8).abs() < 1e-3 && (hedge.height() - 1.45).abs() < 1e-3);
    assert!(!city.can_stand(middle, 0.32, 0.0));
    // The hedge around the tables of a café is an area, full of leaves.
    let full = city.shrubs().iter().find(|shrubs| {
        shrubs.habit() == ShrubHabit::Clipped && shrubs.outline().contains(Vec2::new(226.9, -455.7))
    });
    assert!(full.is_some());
    // In the beds of the station there are bushes and tufts.
    // Those before the castle grow out of pots, and are as high as a chest.
    let in_pots = |shrubs: &Shrubs| by_the_castle(city, shrubs.outline().centroid());
    let beds = |habit| {
        city.shrubs()
            .iter()
            .filter(move |shrubs| shrubs.habit() == habit && !in_pots(shrubs))
    };
    let pots: Vec<_> = city.shrubs().iter().filter(|one| in_pots(one)).collect();
    assert!(pots.len() >= 24 && pots.iter().all(|pot| pot.height() > 0.6));
    assert!(beds(ShrubHabit::Loose).count() >= 9 && beds(ShrubHabit::Tufts).count() >= 2);
    // One wades through the low ones.
    let bushes = beds(ShrubHabit::Loose).map(|bed| bed.outline().interior_point());
    assert!(bushes.filter(|at| city.can_stand(*at, 0.32, 0.0)).count() >= 7);

    let tree_at = |place: Vec2| {
        city.props()
            .iter()
            .filter(|prop| prop.at.distance(place) < 1.5)
            .find_map(|prop| match prop.kind {
                PropKind::Tree(tree) => Some(tree),
                _ => None,
            })
    };
    // The planes in front of the station, as tall as the shadow of one says.
    for place in [
        Vec2::new(500.5, 329.0),
        Vec2::new(509.0, 323.5),
        Vec2::new(431.0, 371.0),
        Vec2::new(474.5, 295.5),
    ] {
        let tree = tree_at(place).expect("a plane");
        assert_eq!(tree.form(), TreeForm::Plane);
        assert!((tree.height() - 14.0).abs() < 1e-3);
    }
    // The stone pine of via dei Cavalieri, and the one at the bridge.
    for place in [Vec2::new(-142.0, 375.0), Vec2::new(-331.0, 348.5)] {
        assert_eq!(
            tree_at(place).map(|tree| tree.form()),
            Some(TreeForm::StonePine)
        );
    }
}

/// The buildings that stand on a portico on piers somebody measured.
fn on_piers(city: &City) -> Vec<(&Building, &rimini_domain::colonnade::Colonnade)> {
    city.buildings()
        .iter()
        .filter_map(|building| Some((building, building.seen()?.1.portico()?)))
        .collect()
}

#[test]
fn one_walks_under_the_porticoes_at_the_end_of_the_corso_and_their_piers_stop() {
    let city = &rimini().city;
    let mut porticoes = on_piers(city);
    let near_the_arch =
        |portico: &rimini_domain::colonnade::Colonnade| portico.arms()[0].at(0.0, 0.0).y < -300.0;
    assert_eq!(
        porticoes
            .iter()
            .filter(|(_, portico)| near_the_arch(portico))
            .count(),
        7
    );
    // And those of the square of the Three Martyrs, where the two halves of
    // the loggia of the tower go round its foot: see the test of its own.
    porticoes.retain(|(_, portico)| near_the_arch(portico));
    // The post office and the block across from it, each with its wing on
    // the square, and the three houses towards the centre.
    let mut piers = 0;
    for (house, portico) in &porticoes {
        let base = level(city.terrain(), house);
        let (_, inner) = portico.pier_line();
        let aisle = f32::midpoint(inner, portico.depth());
        for arm in portico.arms() {
            for pier in arm.piers() {
                assert!(!city.is_free(arm.at(*pier, inner - 0.3), BODY_RADIUS));
                piers += 1;
            }
            // Behind the piers one stands all along it, on its floor.
            let (from, to) = arm.span();
            let mut at = from + 1.5;
            while at < to - 1.5 {
                let point = arm.at(at, aisle);
                assert!(city.is_free(point, BODY_RADIUS), "{:?} {point}", house.id());
                // (On the square the ground climbs a hand over it.)
                if let Some(floor) = arm.floor() {
                    let over = walked(city, point, arm.along(), 0).ground() - base - floor;
                    assert!((-0.01..0.25).contains(&over), "{point}: {over}");
                }
                at += 0.5;
            }
        }
    }
    assert!(piers >= 40, "{piers} piers");
}

#[test]
fn one_walks_into_the_porticoes_at_the_end_of_the_corso_from_the_street() {
    use rimini_domain::seen::Side;

    let city = &rimini().city;
    let porticoes = on_piers(city);
    // From one end of the three houses to the other without a stop: 35 m.
    let mut row: Vec<_> = porticoes
        .iter()
        .filter(|(house, portico)| {
            portico.arms()[0].at(0.0, 0.0).y < -300.0
                && (level(city.terrain(), house) - 3.6).abs() < 0.01
                && portico.arms()[0].side() == Side::Front
        })
        .map(|(_, portico)| *portico)
        .collect();
    row.sort_by(|a, b| {
        let start =
            |portico: &rimini_domain::colonnade::Colonnade| portico.arms()[0].at(0.0, 0.0).x;
        start(a).total_cmp(&start(b))
    });
    assert_eq!(row.len(), 3);
    let first = &row[0].arms()[0];
    let start = first.at(1.5, 2.2);
    let end = walked(city, start, first.along(), 25);
    assert!(
        end.position().distance(start) > 33.0,
        "stopped at {}",
        end.position()
    );

    // Between every two piers of the houses one comes in from the street,
    // and the wall at the back stops.
    for portico in &row {
        let arm = &portico.arms()[0];
        for pair in arm.piers().windows(2) {
            let middle = f32::midpoint(pair[0], pair[1]);
            let walker = walked(city, arm.at(middle, -2.0), arm.inwards(), 6);
            let deep = (walker.position() - arm.at(middle, 0.0)).dot(arm.inwards());
            assert!(
                (deep - portico.depth() + BODY_RADIUS).abs() < 0.1,
                "{deep} m in"
            );
        }
    }

    // From the square one comes in between any two piers of the post office
    // and of the block across from it.
    let mut open = 0;
    for (_, portico) in &porticoes {
        for arm in portico.arms() {
            if arm.side() == Side::Front || !arm.railed().is_empty() || arm.floor().is_none() {
                continue;
            }
            for pair in arm.piers().windows(2) {
                let middle = f32::midpoint(pair[0], pair[1]);
                let walker = walked(city, arm.at(middle, -1.0), arm.inwards(), 6);
                let deep = (walker.position() - arm.at(middle, 0.0)).dot(arm.inwards());
                assert!(deep > portico.depth() - 1.0, "{deep} m in at {middle}");
                open += 1;
            }
        }
    }
    assert!(open >= 9, "{open} bays on the square");

    // The stair across from the post office climbs from the Corso to the
    // floor of its portico; beside it a railing stops.
    let (stair, arm, floor) = porticoes
        .iter()
        .find_map(|(house, portico)| {
            let base = level(city.terrain(), house);
            let arm = portico.arms().iter().find(|arm| !arm.steps().is_empty())?;
            Some((arm.steps()[0], arm, base + arm.floor()?))
        })
        .expect("the stair");
    let up = walked(
        city,
        arm.at(f32::midpoint(stair.0, stair.1), -1.5),
        arm.inwards(),
        4,
    );
    assert!((up.ground() - floor).abs() < 0.02, "{}", up.ground());
    let rail = arm.railed().first().expect("a railing");
    let foot = arm.at(f32::midpoint(rail.0, rail.1), -1.5);
    let stopped = walked(city, foot, arm.inwards(), 4);
    assert!((stopped.position() - foot).dot(arm.inwards()) < 2.0);
}

#[test]
fn the_lawn_by_the_arch_has_its_ruins_and_the_palace_across_its_pavement() {
    use rimini_domain::city::{ElementId, ElementSource};

    let city = &rimini().city;
    // The ruin in its two pieces, the low wall by the hedge and the block at
    // its end, the two benches: each stops where the picture from the air
    // shows it, whoever walks at it from the lawn...
    let across = Vec2::new(-0.66, 0.75);
    for (x, y) in [
        (236.99, -451.76),
        (240.39, -448.56),
        (258.42, -451.86),
        (251.01, -457.67),
        (243.85, -433.64),
        (246.05, -432.18),
    ] {
        let middle = Vec2::new(x, y);
        // One second: longer, one slides along the bench and around it.
        let walker = walked(city, middle - across * 1.0, across, 1);
        let short = (middle - walker.position()).dot(across);
        assert!(short > 0.2, "{x} {y}: {short}");
    }
    // ...and one passes between the two pieces of the ruin.
    let gap = Vec2::new(238.69, -450.01);
    let walker = walked(city, gap - across * 1.4, across, 3);
    assert!((walker.position() - gap).dot(across) > 1.0);
    // Of the walls towards the sea only what the survey saw: 5 m, not 7.5.
    let walls = city
        .barriers()
        .iter()
        .find(|barrier| barrier.id() == ElementId::of(ElementSource::Way, 32_574_057))
        .expect("the walls");
    assert!((walls.height() - 5.0).abs() < 1e-3);
    // The pavement of the palace at numbers 12-16 is slabs, the street cobbles.
    let paved = |x: f32, y: f32| {
        city.areas().iter().any(|area| {
            area.kind() == AreaKind::Square(rimini_domain::city::Paving::Slabs)
                && area.outline().contains(Vec2::new(x, y))
        })
    };
    assert!(paved(212.4, -352.4), "in front of the palace");
    assert!(paved(223.8, -347.0), "under the portico across the street");
}

#[test]
fn one_comes_as_far_as_the_leaves_of_the_doors_that_stand_back_in_their_walls() {
    use rimini_domain::floor::portico::DOORWAY;
    use rimini_domain::floor::theatre::{LEAF, RECESS, door_of};

    let city = &rimini().city;
    // The doors in the flank of the theatre towards piazza Malatesta.
    let theatre = city
        .buildings()
        .iter()
        .find_map(Building::playhouse)
        .expect("the theatre");
    let flanks = &theatre.measures().flanks;
    let doors: Vec<&Bay> = flanks
        .right
        .iter()
        .filter(|bay| door_of(bay.ground).is_some())
        .collect();
    assert_eq!(doors.len(), 4);
    for bay in doors {
        let half = theatre.width_at(bay.at) * 0.5;
        let walker = walked(city, theatre.at(half + 3.0, bay.at), -theatre.along(), 4);
        let out = (walker.position() - theatre.measures().foot).dot(theatre.along()) - half;
        let wanted = BODY_RADIUS - RECESS - LEAF;
        assert!((out - wanted).abs() < 0.01, "{out} m at {}", bay.at);
    }
    // The doorway of the bell tower, at the top of the stair of the Arengo:
    // from the landing one goes on into it, on the same level.
    let tower = city
        .buildings()
        .iter()
        .find(|building| building.id().to_string() == "way 1544545345")
        .expect("the tower");
    let front = tower.front().expect("its walls");
    let (from, to) = tower
        .outline()
        .edges()
        .find(|(from, to)| (*to - *from).perp_dot(front.towards()) < -3.0)
        .expect("the wall towards the square");
    let inwards = -front.towards();
    let start = from.midpoint(to) - inwards * 1.0;
    let walker = walked(city, start, inwards, 3);
    let deep = (walker.position() - from).dot(inwards);
    assert!((deep - (DOORWAY - BODY_RADIUS)).abs() < 0.05, "{deep} m in");
    let sill = level(city.terrain(), tower) + 7.87;
    assert!((walker.ground() - sill).abs() < 0.03, "{}", walker.ground());
}

#[test]
fn the_stair_of_the_arengo_has_its_lion_its_slabs_and_a_way_under_it() {
    let city = &rimini().city;
    let palace = city
        .buildings()
        .iter()
        .find(|building| building.name() == Some("Palazzo dell'Arengo"))
        .expect("the Arengo");
    let front = palace.front().expect("its front");
    let (corner, along, stair) = palace
        .outline()
        .edges()
        .find_map(|(from, to)| {
            let along = (to - from).normalize_or_zero();
            let seen = front.openings_along(from, along, from.distance(to));
            seen.stair.map(|stair| (from, along, stair))
        })
        .expect("the stair");
    let trim = stair.trim;
    assert!(trim.beast.is_some() && trim.before.is_some() && trim.beside.is_some());
    // From the lane towards Palazzo Garampi one goes in under the steps, as
    // far as the wall of the palace, on the ground.
    let arch = trim.arch.expect("the arch under the stair");
    let out = Vec2::new(along.y, -along.x);
    let place = |x: f32, away: f32| corner + along * x + out * away;
    let middle = f32::midpoint(arch.at, arch.to) - 1.0;
    let walker = walked(city, place(middle, stair.width + 2.0), -out, 4);
    let away = (walker.position() - corner).dot(out);
    assert!((away - BODY_RADIUS).abs() < 0.1, "{away} m from the wall");
    let level = city.ground(walker.position());
    assert!((walker.feet() - level).abs() < 0.05, "on the ground");
    // Over the same place there are steps, a storey up.
    let up = city.support(place(middle, 1.5), level + 9.0).height() - level;
    assert!((4.0..7.0).contains(&up), "{up} m over the ground");
}

#[test]
fn the_irons_and_the_stones_of_the_podesta_are_those_of_its_photographs() {
    use rimini_domain::front::{ArcadeFront, Portal};

    let city = &rimini().city;
    let front = |name: &str| -> &ArcadeFront {
        city.buildings()
            .iter()
            .find(|building| building.id().to_string() == name)
            .and_then(Building::front)
            .expect("its front")
    };
    // A square of ornament in the grate of each arch, over its springing;
    // the imposts carved.
    let palace = front("way 1540035100").gothic();
    let rosette = palace.grate.and_then(|grate| grate.rosette);
    assert_eq!(rosette.map(|it| (it.at, it.side)), Some((4.29, 0.8)));
    assert!(palace.carved && palace.portal.is_none());
    // The doorway between the two palaces: its gate is shut, and one stops
    // on the last step, half way through the wall.
    let doorway = city
        .buildings()
        .iter()
        .find(|building| {
            let front = building.front();
            front.is_some_and(|front| front.gothic().portal.is_some())
        })
        .expect("the doorway");
    let front = doorway.front().expect("its front");
    let portal: Portal = front.gothic().portal.expect("its portal");
    assert_eq!((portal.gate, portal.band), (Some(1.85), 0.75));
    let axis = front.axes().next().expect("one arch");
    let walker = walked(city, front.at(axis, -1.5), -front.towards(), 4);
    let deep = (walker.position() - front.from()).dot(-front.towards());
    let wanted = front.thick() * 0.5 - BODY_RADIUS;
    assert!((deep - wanted).abs() < 0.05, "{deep} m in");
}

#[test]
fn one_climbs_the_stairs_of_the_park_by_the_bridge_step_by_step() {
    use rimini_domain::floor::Top;
    use rimini_domain::shape::Polyline;

    let import = rimini();
    let city = &import.city;
    assert!(import.report.stairs.0 >= 20, "{:?}", import.report.stairs);
    // From the top down, flight after flight with the square plates between
    // them: the stair from the road at the head of the bridge to the water
    // (way/1097840370, as many steps as the map counts), and the one across
    // the basin (way/1097840411 and 1097840412). They climb what the survey
    // of the Region climbs from one end to the other: 3.7 and 2.8 m.
    let by_the_bridge = [
        (-306.8, 241.2),
        (-306.5, 244.7),
        (-306.2, 246.8),
        (-305.9, 249.3),
        (-305.7, 251.4),
        (-305.5, 254.6),
        (-306.1, 256.4),
        (-310.6, 262.2),
    ];
    let across = [
        (-428.0, 342.6),
        (-426.3, 338.2),
        (-423.8, 333.1),
        (-423.2, 330.4),
        (-419.9, 325.4),
    ];
    for (name, down, steps, climb) in [
        ("by the bridge", &by_the_bridge[..], 29, 3.8),
        ("across the basin", &across[..], 22, 2.8),
    ] {
        let line = Polyline::new(down.iter().rev().map(|&(x, y)| told(city, x, y)))
            .expect("the line of the stair");
        let own = city.walkways().iter().filter(|own| {
            line.distance_to(own.at()) < 0.4
                && own.floors().iter().all(|floor| floor.top() == Top::Grated)
        });
        let count: usize = own.map(|own| own.floors().len()).sum();
        // Where the ground of the city is nearly level a step is a board
        // let into it.
        let flat = city.inlays().iter().filter(|board| {
            board.stone() == Stone::Grate && line.distance_to(board.middle()) < 0.3
        });
        assert_eq!(count + flat.count(), steps, "{name}");
        // From its foot, corner after corner, up to its top.
        let mut feet = city.standing(line.points()[0]).height();
        let start = feet;
        for pair in line.points().windows(2) {
            let long = pair[0].distance(pair[1]);
            let mut gone = 0.0;
            while gone < long {
                let at = pair[0].lerp(pair[1], gone / long);
                let next = city.support(at, feet).height();
                let rise = next - feet;
                // Between two boards one is on the grass, a hand lower.
                assert!(
                    (-0.1..=0.26).contains(&rise),
                    "{name}: {rise} m at once, from {feet}, {gone} m after {}",
                    pair[0] - told(city, 0.0, 0.0)
                );
                feet = next;
                gone += 0.1;
            }
        }
        assert!(
            (feet - start - climb).abs() < 0.4,
            "{name}: {} m",
            feet - start
        );
    }
}

#[test]
fn one_walks_through_the_old_fish_market_from_the_square_to_the_lanes() {
    let import = rimini();
    let city = &import.city;
    let markets: Vec<&Building> = city
        .buildings()
        .iter()
        .filter(|building| building.name() == Some("Antica Pescheria"))
        .collect();
    // One building, whatever path the map draws through it.
    assert_eq!(markets.len(), 1);
    let hall = markets[0].loggia().expect("its measures hold together");
    let measures = hall.measures();
    assert_eq!(hall.openings().count(), 9);
    let axis = measures.axis;
    let along = |point: Vec2| (point - measures.foot).dot(axis);
    // From piazza Cavour under each of the three arches: down the aisle to
    // the lane behind, and into the two lanes beside it.
    let aisle = walked(city, hall.on_the_front(0.0, -5.0), axis, 36);
    assert!(along(aisle.position()) > measures.length + 1.0);
    for x in [-measures.front.side.0, measures.front.side.0] {
        let lane = walked(city, hall.on_the_front(x, -4.0), axis, 6);
        assert!(along(lane.position()) > 3.0, "{x}");
    }
    // Through every arch of the sides, from the lane as far as the counter.
    let counters = measures.counters.expect("its counters");
    for (from, to) in hall.openings() {
        for side in [-1.0, 1.0] {
            let s = f32::midpoint(from, to);
            let start = hall.at(side * (measures.hall.half + 0.7), s);
            let walker = walked(city, start, -hall.across() * side, 3);
            let off = (walker.position() - measures.foot).dot(hall.across()) * side;
            if (s - measures.length * 0.5).abs() < 1.0 {
                // In the middle there is a way between the counters.
                assert!(off < counters.across.0, "{side} {s}: {off}");
            } else {
                let stopped = (off - counters.across.1 - BODY_RADIUS).abs();
                assert!(stopped < 0.03, "{side} {s}: {off}");
            }
        }
    }
    // A pier, a counter, a bowl and a post stop.
    for (from, to) in hall.piers() {
        assert!(!city.is_free(hall.at(2.6, f32::midpoint(from, to)), BODY_RADIUS));
    }
    for corner in hall.corners() {
        assert!(!city.is_free(corner[0].midpoint(corner[1]), BODY_RADIUS));
    }
    assert!(!city.is_free(hall.at(-1.5, 15.0), BODY_RADIUS));
    assert!(!city.is_free(hall.at(0.92, measures.length + 1.2), BODY_RADIUS));
}

#[test]
fn one_walks_all_around_the_square_of_the_three_martyrs_under_its_porticoes() {
    let city = &rimini().city;
    let porticoes: Vec<_> = on_piers(city)
        .into_iter()
        .filter(|(_, portico)| portico.arms()[0].at(0.0, 0.0).y > -300.0)
        .collect();
    assert_eq!(porticoes.len(), 17);
    // Between every two piers one comes in from the square; a pier stops.
    let mut ways = 0;
    for (_, portico) in &porticoes {
        let (near, inner) = portico.pier_line();
        let half = portico.pier_width() * 0.5;
        for arm in portico.arms() {
            for pier in arm.piers() {
                let on_it = arm.at(*pier, f32::midpoint(near, inner));
                assert!(!city.is_free(on_it, BODY_RADIUS), "{on_it}");
            }
            for pair in arm.piers().windows(2) {
                if pair[1] - pair[0] < half * 2.0 + 1.4 {
                    continue;
                }
                let at = f32::midpoint(pair[0], pair[1]);
                let end = walked(city, arm.at(at, -1.0), arm.inwards(), 2);
                let into = (end.position() - arm.at(at, 0.0)).dot(arm.inwards());
                assert!(into > inner + 0.8, "{} {at}: {into}", end.position());
                ways += 1;
            }
        }
    }
    assert!(ways >= 45, "{ways} ways in");

    // From one end to the other of each row without coming out: the houses
    // on the south-west side, those on the south one, and the side of the
    // tower, through the two arches of its loggia.
    let rows: [&[(f32, f32)]; 3] = [
        &[
            (28.3, -138.0),
            (30.9, -148.6),
            (34.9, -159.2),
            (38.2, -166.6),
            (50.4, -180.0),
        ],
        &[(86.3, -209.1), (76.2, -203.1), (69.0, -198.2)],
        &[(51.5, -105.2), (72.4, -135.3)],
    ];
    for row in rows {
        for pair in row.windows(2) {
            let (from, to) = (Vec2::from(pair[0]), Vec2::from(pair[1]));
            let away = from.distance(to);
            let end = walked(city, from, to - from, (away / 1.2) as u32 + 2);
            assert!(
                end.position().distance(from) > away - 0.6,
                "{from} to {to}: stopped at {}",
                end.position()
            );
        }
    }
    for arch in [(72.2, -137.6), (77.9, -145.8)] {
        assert!(city.is_free(Vec2::from(arch), BODY_RADIUS), "{arch:?}");
    }
}

#[test]
fn the_roofs_carry_what_was_seen_on_them_and_elsewhere_what_is_usual() {
    use rimini_domain::city::{ElementId, ElementSource};
    use rimini_domain::on_roof::{Known, OnRoof, OnRoofKind};

    let import = rimini();
    let (city, report) = (&import.city, &import.report);
    let counts = report.on_roofs;
    assert!(counts.seen >= 500, "{report}");
    // Houses told anew from their block may leave a few without a roof.
    let lost: Vec<_> = report
        .left_out
        .iter()
        .filter(|(reason, _)| reason.starts_with("cosa vista"))
        .collect();
    let many: usize = lost.iter().map(|(_, labels)| labels.len()).sum();
    assert!(many <= 20, "{lost:?}");
    // About one chimney and one pipe for so much roof as in the squares: a
    // few thousand, not one for every house.
    assert!((2000..5000).contains(&counts.estimated), "{report}");

    let things = |known: Known| -> Vec<(&Building, &OnRoof)> {
        city.buildings()
            .iter()
            .flat_map(|building| {
                building
                    .on_roof()
                    .iter()
                    .map(move |thing| (building, thing))
            })
            .filter(|(_, thing)| thing.known() == known)
            .collect()
    };
    assert_eq!(things(Known::Seen).len(), counts.seen);
    assert_eq!(things(Known::Estimated).len(), counts.estimated);
    // In the squares, and on what somebody measured, only what was seen.
    let squares = [
        (-133.0, -9.0, 85.0),
        (-255.0, 265.0, 80.0),
        (262.0, -400.0, 90.0),
        (480.0, 350.0, 100.0),
        (68.0, -165.0, 80.0),
    ];
    for (building, _) in things(Known::Estimated) {
        let middle = building.outline().centroid();
        for (x, y, radius) in squares {
            assert!(
                middle.distance(Vec2::new(x, y)) > radius - 1.0,
                "{:?} at {middle}",
                building.id()
            );
        }
        let measured = building.front().is_some()
            || building.elevation().is_some()
            || building.seen().is_some();
        assert!(!measured && building.playhouse().is_none());
    }
    // Palazzo del Podestà: a chimney on the slope away from the square and
    // skylights on both; the roof of the Arengo is bare.
    let palace = |number: u64| {
        city.buildings()
            .iter()
            .filter(|building| building.look_id() == ElementId::of(ElementSource::Way, number))
            .flat_map(Building::on_roof)
            .collect::<Vec<_>>()
    };
    let podesta = palace(1_540_035_100);
    let chimneys = podesta
        .iter()
        .filter(|thing| matches!(thing.kind(), OnRoofKind::Chimney { .. }));
    assert_eq!(chimneys.count(), 1, "{podesta:?}");
    let panes = podesta
        .iter()
        .filter(|thing| thing.kind() == OnRoofKind::Skylight);
    assert_eq!(panes.count(), 7);
    assert_eq!(palace(223_827_843).len(), 0);
}

#[test]
fn the_cubes_at_the_arch_have_the_colour_somebody_saw_standing_on_them() {
    use rimini_domain::city::{ElementId, ElementSource};

    let import = rimini();
    let tone = |number: u64| {
        import
            .city
            .areas()
            .iter()
            .find(|area| area.id() == ElementId::of(ElementSource::Way, number))
            .and_then(Area::tone)
    };
    // Before the Arch of Augustus and behind it: the same stone.
    let stone = Some(Tone::FromTheGround(Colour([0x7f, 0x7c, 0x76])));
    assert_eq!([tone(1_104_962_090), tone(1_104_962_089)], [stone, stone]);
    // The other squares keep the hint of the picture from the air, but for
    // the parts of piazza Tre Martiri, seen in the sun by somebody there, and
    // for piazza Malatesta: the square and the strip of it round the basin,
    // the two halves of the basin, the garden, and the three floors of the
    // yards of the castle.
    let sun = import
        .city
        .inlays()
        .iter()
        .find(|inlay| matches!(inlay, Inlay::Sun { .. }))
        .expect("the sun of the square")
        .middle();
    let from_the_ground = import
        .city
        .areas()
        .iter()
        .filter(|area| area.outline().centroid().distance(sun) > 60.0)
        .filter(|area| matches!(area.tone(), Some(Tone::FromTheGround(_))));
    let (castle, others): (Vec<&Area>, Vec<&Area>) =
        from_the_ground.partition(|area| by_the_castle(&import.city, area.outline().centroid()));
    // Two under and before the arch, one between them, one across the street.
    assert_eq!((castle.len(), others.len()), (8, 4));
}

/// Whether a place is in piazza Malatesta: the castle, its garden, the basin.
fn by_the_castle(city: &City, at: Vec2) -> bool {
    told(city, -300.0, -130.0).distance(at) < 110.0
}

/// A place told in metres from the middle of the map, as the scripts tell
/// it (`docs/DATI.md`): the city counts from the middle of its buildings.
fn told(city: &City, x: f32, y: f32) -> Vec2 {
    let here = LatLon::new(
        44.060_799_8 + f64::from(y) / 110_950.0,
        12.567_614_6 + f64::from(x) / (111_320.0 * 44.060_799_8_f64.to_radians().cos()),
    );
    here.map_or(Vec2::NAN, |here| city.projection().to_plan(here))
}

#[test]
fn the_low_quays_of_the_harbour_are_at_the_foot_of_the_walls_and_the_stairs_go_down_to_them() {
    use rimini_domain::city::StreetKind;

    let import = rimini();
    let city = &import.city;
    // Along the harbour and round the basin before the bridge of Tiberius;
    // the other ground of its own are the two terraces on each side of the
    // walls beside Porta Montanara and, before the castle, the two halves of
    // the basin with the ramp of boards; and the sunken court before the
    // temple, 29 planes with the streets
    // around it.
    let along = |north: bool| {
        let quays = city.terrain().quays().iter();
        quays
            .filter(|quay| (quay.outline().centroid().y > 200.0) == north)
            .count()
    };
    assert_eq!((along(true), along(false)), (78 + 13, 4 + 3 + 29));
    assert_eq!(import.report.quays, 127);
    assert!(
        !import
            .report
            .left_out
            .contains_key("banchina con misure che non stanno insieme")
    );
    // Half a metre above the sea on both banks, as the laser saw them, and
    // the street of the town at four and a half right behind the wall.
    for (x, y) in [
        (-179.0, 353.0),
        (-120.0, 400.0),
        (-40.0, 460.0),
        (-196.0, 394.0),
    ] {
        let at = told(city, x, y);
        let level = city.ground(at);
        assert!((level - 0.5).abs() < 0.12, "{x} {y}: {level}");
        assert!(city.is_free(at, BODY_RADIUS), "{x} {y}");
    }
    let street = city.ground(told(city, -183.0, 344.0));
    assert!((street - 4.4).abs() < 0.25, "{street}");
    // The floating footbridge lies on the water, and one walks over it from
    // quay to quay.
    let (town, borgo) = (told(city, -198.5, 339.6), told(city, -223.0, 369.5));
    let middle = city.ground(town.midpoint(borgo));
    assert!((middle - 0.55).abs() < 0.05, "{middle}");
    let walker = walked(city, town, borgo - town, 30);
    assert!(
        (walker.position() - town).length() > 36.0,
        "{}",
        walker.position()
    );
    // The two stairs by via dei Cavalieri: from the quay to the landing.
    for (foot, bend, top) in [
        ((-170.6, 356.6), (-155.5, 365.6), 17.0),
        ((-146.6, 380.6), (-152.0, 370.6), 10.0),
    ] {
        let foot: (f32, f32) = foot;
        let (foot, bend) = (told(city, foot.0, foot.1), told(city, bend.0, bend.1));
        assert!((city.standing(foot).height() - 0.5).abs() < 0.1, "{foot}");
        let walker = walked(city, foot, bend - foot, 16);
        let feet = walker.feet();
        assert!((feet - 4.3).abs() < 0.3, "{feet} at {}", walker.position());
        assert!(walker.position().distance(foot) > top - 1.0);
    }
    // The metal one: twenty steps to a landing, and from it to the street.
    let foot = told(city, -90.7, 418.5);
    let up = walked(city, foot, Vec2::new(11.4, 7.0), 5);
    let (feet, landing) = (up.feet(), up.position());
    assert!((feet - 3.72).abs() < 0.12, "{feet} at {landing}");
    let mut ashore = up;
    let across = told(city, -72.0, 419.3) - landing;
    ashore.look(rimini_domain::math::yaw_towards(across), 0.0);
    let ahead = rimini_domain::walk::WalkInput {
        forward: rimini_domain::units::Axis::clamped(1.0),
        ..Default::default()
    };
    for _ in 0..3 * rimini_domain::units::TICK_RATE {
        ashore.step(city, &ahead);
    }
    let feet = ashore.feet();
    assert!(
        (feet - 3.72).abs() < 0.25,
        "{feet} at {}",
        ashore.position()
    );
    assert!(ashore.position().distance(landing) > 7.0);
    // Every stair of the map that goes down to a quay has its steps now.
    let stairs = city
        .streets()
        .iter()
        .filter(|street| street.kind() == StreetKind::Steps);
    let (all, climbed) = (stairs.count(), import.report.stairs.0);
    assert!(all >= 40 && climbed >= 23, "{climbed} of {all}");
}

#[test]
fn the_bridges_of_the_harbour_are_where_and_as_wide_as_the_survey_of_the_region_has_them() {
    use rimini_domain::city::Street;

    let city = &rimini().city;
    // The middle of the bridge of Tiberius, 1.7 m downstream of the map.
    let old = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Bridge(bridge) => Some(bridge),
            _ => None,
        })
        .expect("the old bridge");
    let middle = old.from().midpoint(old.to());
    assert!(middle.distance(told(city, -303.1, 316.1)) < 0.3, "{middle}");
    // Each of the two of today is one deck, with its cycle paths on it.
    let decks: Vec<&Street> = city
        .streets()
        .iter()
        .filter(|s| s.deck().is_some())
        .collect();
    assert_eq!(decks.len(), 2);
    for (name, middle, long, wide, level) in [
        ("Viale Giacomo Matteotti", (-29.5, 503.5), 44.6, 17.3, 4.3),
        ("Ponte della Resistenza", (178.9, 758.9), 44.7, 14.6, 3.0),
    ] {
        let street = decks
            .iter()
            .find(|street| street.name() == Some(name))
            .expect(name);
        let deck = street.deck().expect("a deck");
        let found = deck.from().midpoint(deck.to());
        assert!(
            found.distance(told(city, middle.0, middle.1)) < 0.4,
            "{name}: {found}"
        );
        assert!((deck.from().distance(deck.to()) - long).abs() < 0.3);
        assert!((deck.width() - wide).abs() < 0.3);
        assert!(
            (city.ground(found) - level).abs() < 0.12,
            "{}",
            city.ground(found)
        );
        assert!(!city.is_water(found) && city.is_free(found, BODY_RADIUS));
    }
}

#[test]
fn porta_montanara_is_its_blocks_where_the_picture_from_the_air_shows_it() {
    let import = rimini();
    let city = &import.city;
    let arch = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Arch(arch) if arch.name() == Some("Porta Montanara") => Some(arch),
            _ => None,
        })
        .expect("the gate");
    let blocks = arch.blocks().expect("block by block");
    assert_eq!((blocks.outer().len(), blocks.inner().len()), (83, 83));
    assert!((arch.opening_width() - 3.45).abs() < 1e-3 && (arch.depth() - 2.15).abs() < 1e-3);
    // Where it is on the picture from the air, looking down via Garibaldi:
    // out of town is south-west, 232 degrees.
    assert!(arch.centre().distance(told(city, -194.6, -386.6)) < 0.3);
    let through = arch.through();
    assert!(
        (through.x - 0.790).abs() < 0.01 && (through.y - 0.613).abs() < 0.01,
        "{through}"
    );
    // One walks under it, and not into its piers; over the low steps of the
    // longer pier there is only air.
    let at = |along: f32, inwards: f32| arch.centre() + arch.across() * along + through * inwards;
    for inwards in [-4.0, -1.0, 0.0, 1.0, 4.0] {
        assert!(city.is_free(at(0.0, inwards), BODY_RADIUS), "{inwards}");
    }
    assert!(!city.is_free(at(2.6, 0.0), BODY_RADIUS) && !city.is_free(at(-2.6, 0.0), BODY_RADIUS));
    assert!(blocks.steps(true)[0].0 > 4.0 && blocks.steps(false)[0].0 < 3.6);
}

#[test]
fn the_brick_stair_of_the_square_by_the_water_climbs_to_the_town() {
    let city = &rimini().city;
    let up = |x: f32, y: f32| city.standing(told(city, x, y)).height();
    // From the court of brick, half a metre over the sea...
    let court = up(-389.0, 358.0);
    assert!((court - 0.6).abs() < 0.1, "{court}");
    // ... the first flight goes to the landing against the water, the
    // second comes back to the level of the town (levels by the laser).
    let at = |a: f32, b: f32| {
        up(
            -380.3 + a * 0.618 + b * 0.786,
            360.2 - a * 0.786 + b * 0.618,
        )
    };
    let landing = at(8.0, 4.0);
    let town = at(0.0, 5.7);
    assert!((landing - 2.48).abs() < 0.12, "{landing}");
    assert!((town - 4.2).abs() < 0.15, "{town}");
    // Every step one a leg can climb.
    let mut before = court;
    for step in 0..12_u8 {
        let height = at(1.6 + 0.4 * f32::from(step), 1.8);
        assert!(height - before < 0.2 && height > before, "{step}: {height}");
        before = height;
    }
}

#[test]
fn where_the_national_laser_flew_the_town_is_as_high_as_it_saw_it() {
    use rimini_domain::city::BarrierKind;
    let import = rimini();
    let city = &import.city;

    // Houses nobody measured by hand: the eaves the laser of 2008 found
    // (`scripts/laser_nazionale.py`), under the roof it found. Under the
    // coarse model they were from 1.3 to 2.3 m higher.
    for (at, eaves, roof) in [
        // Behind the Pescheria, a gable across the lane.
        (Vec2::new(-123.0, -103.0), 11.6, RoofShape::Gabled),
        // The long wing on the Corso near the church of the Servi.
        (Vec2::new(-202.7, 202.2), 13.45, RoofShape::Gabled),
        // A house near the station, four slopes.
        (Vec2::new(375.9, 296.0), 6.55, RoofShape::Hipped),
    ] {
        let house = city.building_at(at).expect("a house");
        assert!(
            (house.eaves() - eaves).abs() < 0.3,
            "{at}: {}",
            house.eaves()
        );
        assert_eq!(house.roof(), Some(roof), "{at}");
        assert!(house.roof_survey().is_some(), "{at}");
    }

    // Viale San Gottardo 32: its terrace, the floor set back on it and the
    // head of the stairs, each drawn by hand and as high as it was measured.
    // On the corner a small hut under the trees is not as high as they are.
    for (east, north, eaves) in [
        (-840.6, 411.5, 15.8),
        (-858.6, 413.5, 19.1),
        (-851.6, 412.5, 22.3),
        (-816.0, 582.0, 2.8),
    ] {
        let part = city
            .building_at(told(city, east, north))
            .unwrap_or_else(|| panic!("nothing at {east}, {north}"));
        assert!((part.eaves() - eaves).abs() < 0.4, "{}", part.eaves());
    }

    // The town walls towards the park hold up the ground behind them: they
    // stand a couple of metres over their slope, and have no battlements.
    let walls: Vec<_> = city
        .barriers()
        .iter()
        .filter(|wall| [32_574_063, 32_574_064].contains(&(wall.id().0 & 0xFFFF_FFFF)))
        .collect();
    assert!(walls.len() >= 2, "{} walls", walls.len());
    for wall in walls {
        assert_eq!(wall.kind(), BarrierKind::Wall);
        assert!((2.0..3.0).contains(&wall.height()), "{}", wall.height());
    }

    // The bell towers of Sant'Agostino and of the Servi stand over the town, and no house of their block is as high as they are.
    for (at, height) in [
        (Vec2::new(-101.4, -184.4), 46.2),
        (Vec2::new(-207.2, 150.6), 43.3),
    ] {
        let tower = city
            .monuments()
            .iter()
            .find_map(|monument| match monument {
                Monument::ClockTower(tower) if tower.centre().distance(at) < 1.5 => Some(tower),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no tower at {at}"));
        assert!((tower.levels()[3] - height).abs() < 0.1, "{at}");
        assert_eq!(tower.dials(), 0, "{at}: nobody saw a clock");
        for east in [-6.0_f32, 0.0, 6.0] {
            if let Some(house) = city.building_at(at + Vec2::new(east, 0.0)) {
                assert!(house.eaves() < 25.0, "{at}: {}", house.eaves());
            }
        }
    }
}

#[test]
fn one_walks_out_of_the_ends_of_the_porticoes_nobody_saw_closed() {
    let import = rimini();
    // Four: one of the five in piazza Tre Martiri has been seen since, and
    // is closed.
    assert!(import.report.portico_ends.0 >= 4);
    let city = &import.city;
    let mut out = 0;
    for (house, portico) in on_piers(city) {
        let (_, inner) = portico.pier_line();
        let aisle = f32::midpoint(inner, portico.depth());
        for arm in portico.arms() {
            let (from, to) = arm.span();
            let ends = portico.closed_ends(arm);
            for (end, at, way) in [(ends[0], from, -1.0), (ends[1], to, 1.0)] {
                // Only those on the squares and on the Corso where the rule
                // opened a wall: what is beyond is free.
                let gone = arm.at(at + way * 1.4, aisle);
                if end.is_some() || !city.is_free(gone, BODY_RADIUS) || arm.floor().is_some() {
                    continue;
                }
                let start = arm.at(at - way * 1.6, aisle);
                let walker = walked(city, start, arm.along() * way, 1);
                let went = (walker.position() - start).dot(arm.along() * way);
                assert!(went > 2.5, "{:?} at {gone}: {went} m", house.id());
                out += 1;
            }
        }
    }
    assert!(out >= 10, "{out} ends");
}

#[test]
fn the_ramp_of_the_borgo_goes_from_the_footbridge_up_to_the_street() {
    let city = &rimini().city;
    // Metres along the ramp from the landing, and across it towards the
    // houses, as the script of the quays tells them.
    let at = |along: f32, across: f32| {
        told(
            city,
            -228.3 - 0.929 * along - 0.370 * across,
            375.4 - 0.370 * along + 0.929 * across,
        )
    };
    let corners = [
        at(2.0, -0.7),
        at(13.2, -0.7),
        at(13.2, 1.5),
        at(0.2, 1.5),
        at(0.1, 9.5),
    ];
    let levels = [1.15, 2.05, 2.05, 2.92, 3.5];
    let mut here = corners[0];
    for (turn, (next, level)) in corners.into_iter().zip(levels).enumerate() {
        if turn > 0 {
            // A man walks a metre and a half a second: as long as it takes.
            let seconds = (here.distance(next) / 1.4).ceil() as u32 + 1;
            let mut walker = walked(city, here, next - here, 0);
            let ahead = rimini_domain::walk::WalkInput {
                forward: rimini_domain::units::Axis::clamped(1.0),
                ..Default::default()
            };
            for _ in 0..seconds * rimini_domain::units::TICK_RATE {
                if walker.position().distance(next) < 0.15 {
                    break;
                }
                walker.step(city, &ahead);
            }
            here = walker.position();
            assert!(here.distance(next) < 0.3, "{turn}: stopped at {here}");
        }
        let feet = city.standing(here).height();
        assert!((feet - level).abs() < 0.35, "{turn}: {feet} for {level}");
    }
}

#[test]
fn the_lawns_by_the_bridge_have_their_risers_their_gratings_and_a_parapet() {
    use rimini_domain::city::PropKind;

    let city = &rimini().city;
    let here = told(city, -400.0, 300.0);
    // The boards of the paths and the plates between the stairs, in the lawn.
    let grates = city
        .inlays()
        .iter()
        .filter(|inlay| inlay.stone().is_grate() && inlay.middle().distance(here) < 130.0)
        .count();
    assert!((180..320).contains(&grates), "{grates} boards");
    // Ten risers of steel half a metre high, each with a level strip at its
    // foot: from it one does not climb over, from above one steps down.
    let steel = city.falls().iter().filter(|fall| {
        let high = fall.high.0 - fall.low.0;
        fall.wall.0 == Masonry::Corten && (high - 0.48).abs() < 0.01
    });
    let long: f32 = steel.map(|fall| fall.from.distance(fall.to)).sum();
    assert!((130.0..175.0).contains(&long), "{long} m of risers");
    let (foot, top) = (told(city, -434.2, 326.6), told(city, -434.9, 328.6));
    let rise = city.ground(top) - city.ground(foot);
    assert!((0.4..0.75).contains(&rise), "{rise}");
    let below = walked(city, foot, top - foot, 3).position();
    assert!(below.distance(foot) < 1.2, "over the riser to {below}");
    let above = walked(city, top, foot - top, 3).position();
    assert!(above.distance(top) > 2.5, "stopped above it at {above}");
    // A landing between two stairs is level, as high as the strip beside it.
    let landing = told(city, -444.7, 322.6);
    for (east, north) in [
        (0.0, 0.0),
        (0.6, 0.3),
        (-0.6, -0.3),
        (0.3, -0.6),
        (-0.3, 0.6),
    ] {
        let height = city.ground(landing + Vec2::new(east, north));
        assert!((height - 1.57).abs() < 0.01, "{height}");
    }
    // The court is of bricks, and goes down to the water by three steps.
    let court = city.ground(told(city, -388.0, 358.0));
    assert!((court - 0.6).abs() < 0.01, "{court}");
    let steps: Vec<f32> = [0.3, 0.9, 1.5]
        .map(|out| told(city, -383.4 + 0.62 * out, 355.3 - 0.785 * out))
        .map(|at| city.ground(at))
        .to_vec();
    for (step, height) in steps.iter().zip([0.42, 0.24, 0.06]) {
        assert!((step - height).abs() < 0.01, "{steps:?}");
    }
    // From the pines by the head of the bridge one does not fall into it.
    let by_the_pines = told(city, -332.6, 352.6);
    let stopped = walked(city, by_the_pines, Vec2::new(-0.88, -0.47), 6).position();
    assert!(stopped.distance(by_the_pines) > 1.0, "{stopped}");
    assert!(!city.is_water(stopped), "{stopped}");
    // The row of trees is between the cars and the lawns, not among the cars.
    let (from, to) = (told(city, -455.0, 353.0), told(city, -417.0, 369.0));
    let among_the_cars = city.props().iter().filter(|prop| {
        matches!(prop.kind, PropKind::Tree(_))
            && rimini_domain::shape::distance_to_segment(prop.at, from, to) < 3.0
    });
    assert_eq!(among_the_cars.count(), 0);
}

#[test]
fn the_castle_is_lit_from_its_foot_and_the_pink_stone_from_inside() {
    use rimini_domain::light::{Known, Light, LightKind};

    let import = rimini();
    let city = &import.city;
    let (up, low): (Vec<&Light>, Vec<&Light>) = city
        .lights()
        .iter()
        .filter(|light| by_the_castle(city, light.at()))
        .filter(|light| matches!(light.kind(), LightKind::Flood { .. }))
        .partition(|light| matches!(light.kind(), LightKind::Flood { rise, .. } if rise > 0.0));
    // Twelve look up along the scarps, each before its wall and not in it.
    assert_eq!(up.len(), 12);
    for light in up {
        assert!(city.can_stand(light.at(), 0.1, 0.0), "{}", light.at());
    }
    // Eight are hidden in the step of the garden: four of them were seen.
    assert_eq!(low.len(), 8);
    let seen = low.iter().filter(|light| light.known() == Known::Seen);
    assert_eq!(seen.count(), 4);
}

#[test]
fn the_arch_is_lit_by_the_floodlights_somebody_saw_and_every_light_says_who_saw_it() {
    use rimini_domain::light::{Known, Light, LightKind, of_the_town};

    let import = rimini();
    let city = &import.city;
    let arch = city
        .projection()
        .to_plan(LatLon::new(44.056_945_4, 12.571_118_8).expect("a place"));
    let floods: Vec<&Light> = city
        .lights()
        .iter()
        .filter(|light| matches!(light.kind(), LightKind::Flood { .. }))
        .filter(|light| light.at().distance(arch) < 60.0)
        .collect();
    assert_eq!(floods.len(), 12);
    assert!(floods.iter().all(|light| light.at().distance(arch) < 45.0));
    let seen = floods.iter().filter(|light| light.known() == Known::Seen);
    assert_eq!(seen.count(), 8);
    // The lamps of the map, those people saw, and those of the streets where
    // nobody looked.
    let lights = of_the_town(city);
    let of = |known: Known| lights.iter().filter(|light| light.known() == known).count();
    assert!(of(Known::OnTheMap) > 100, "{}", of(Known::OnTheMap));
    assert!(of(Known::Seen) > 40, "{}", of(Known::Seen));
    assert!((1000..3500).contains(&of(Known::Estimated)));
}

/// What the photographs of the evening show: piazza Cavour has no lamp posts,
/// it is lit from the battlements of its palaces.
#[test]
fn piazza_cavour_is_lit_from_above_and_what_somebody_saw_hangs_on_something() {
    use rimini_domain::light::{Known, LightKind, of_the_town};

    let city = &rimini().city;
    let lights = of_the_town(city);
    let square = Vec2::new(-140.0, -18.0);
    let near = |light: &&rimini_domain::light::Light| light.at().distance(square) < 40.0;
    let posts = lights
        .iter()
        .filter(near)
        .filter(|light| light.kind() == LightKind::Post)
        .count();
    assert_eq!(posts, 0);
    let from_above = lights.iter().filter(near).filter(|light| {
        light.height() > 15.0
            && matches!(light.kind(), LightKind::Flood { rise, .. } if rise < -30.0)
    });
    assert!(from_above.count() >= 4);

    let seen: Vec<_> = city
        .lights()
        .iter()
        .filter(|light| light.known() == Known::Seen && !light.is_a_lamp())
        .collect();
    // Who saw the floodlights saw that no lantern hangs beside them.
    for guess in lights.iter().filter(|light| {
        light.known() == Known::Estimated
            && light.is_a_lamp()
            && city.building_at(light.at()).is_none()
    }) {
        assert!(
            seen.iter()
                .all(|flood| flood.at().distance(guess.at()) >= 17.0),
            "{guess:?}"
        );
    }
    // A floodlight high up is held by the wall behind it or by its pole.
    for flood in seen.iter().filter(|light| light.height() > 1.0) {
        let LightKind::Flood { towards, .. } = flood.kind() else {
            continue;
        };
        let wall = (1..=44).any(|step| {
            let behind = flood.at() - towards * (step as f32 * 0.05);
            city.building_at(behind).is_some()
        });
        let pole = city.props().iter().any(|prop| {
            matches!(prop.kind, PropKind::Pole(_)) && prop.at.distance(flood.at()) < 0.5
        });
        assert!(wall || pole, "in the air: {flood:?}");
    }
    // The masts of the map over its roundabouts and car parks.
    let towers = city
        .props()
        .iter()
        .filter(|prop| matches!(prop.kind, PropKind::LightTower(_)))
        .count();
    assert_eq!(towers, 4);
}

#[test]
fn the_fish_market_and_the_house_beside_it_are_as_dirty_as_somebody_saw_them() {
    use rimini_domain::on_roof::Known;
    use rimini_domain::patina::Wear;

    let import = rimini();
    let (all, seen, _) = import.report.patinas;
    assert!(all >= 2 && seen >= 12, "{all} {seen}");
    // Every one that was written has the wall it is on.
    let lost: Vec<_> = import.report.left_out.iter().collect();
    let on_nothing =
        |(reason, _): &&(&&str, &Vec<String>)| reason.starts_with("superficie vissuta");
    assert_eq!(lost.iter().filter(on_nothing).count(), 0, "{lost:?}");
    let city = &import.city;
    let hall = city
        .buildings()
        .iter()
        .find(|building| building.loggia().is_some())
        .expect("the fish market");
    let house = city
        .building_at(Vec2::new(-121.5, -28.5))
        .expect("the house at the corner of the lane");
    assert!(house.lot().is_some() && house.seen().is_some());
    for building in [hall, house] {
        let patina = city.patina_of(building.id()).expect("a patina");
        let marks = patina.marks();
        assert!(marks.iter().all(|mark| mark.known() == Known::Seen));
        assert!(
            marks
                .iter()
                .any(|mark| matches!(mark.wear(), Wear::Runs { .. }))
        );
    }
    // The stains under the string course are on the square, not in the lane.
    let streaked = city.patina_of(house.id()).expect("a patina").marks();
    let runs = streaked
        .iter()
        .find(|mark| matches!(mark.wear(), Wear::Runs { .. }))
        .expect("streaks");
    let square = Vec2::new(-0.61, 0.79);
    assert!(runs.is_on(square) && !runs.is_on(-square));
}

#[test]
fn castel_sismondo_stands_as_it_was_measured_and_one_walks_through_it() {
    use rimini_domain::castle::Crown;

    let import = rimini();
    let city = &import.city;
    let castle = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Castle(castle) => Some(castle),
            _ => None,
        })
        .expect("the castle");
    let work = |name: &str| {
        let found = castle
            .works()
            .iter()
            .find(|work| work.measures().name == name);
        found.unwrap_or_else(|| panic!("no {name}")).measures()
    };
    // Three towers with a loggia, whose belts run at one height above the
    // sea, and a gate on corbels.
    for (name, top) in [
        ("torre-sud-est", 19.5),
        ("torre-di-mezzo", 24.0),
        ("torre-nord", 21.3),
    ] {
        let tower = work(name);
        assert!(matches!(tower.crown, Crown::Loggia(_)), "{name}");
        assert!(
            (tower.tops[0] - top).abs() < 0.3,
            "{name}: {:?}",
            tower.tops
        );
    }
    for name in [
        "torre-sud-est-scarpa",
        "torre-di-mezzo",
        "torre-nord",
        "palazzo",
        "terrazza",
    ] {
        let belt = work(name).belt.expect("a belt");
        assert!((belt - 14.0).abs() < 0.1, "{name}: {belt}");
    }
    assert!(matches!(
        work("torretta-portale").crown,
        Crown::Corbelled(_)
    ));
    // From the square through the gate into the yard, under the passage
    // into the great yard, and out of the walls.
    let way = [
        (-298.0, -131.6),
        (-302.9, -134.8),
        (-307.0, -137.6),
        (-314.0, -141.6),
        (-326.0, -144.4),
        (-334.0, -145.3),
        (-350.0, -140.5),
        (-362.0, -139.6),
    ];
    for pair in way.windows(2) {
        let (from, to) = (Vec2::from(pair[0]), Vec2::from(pair[1]));
        for step in 0..=20 {
            let at = from.lerp(to, step as f32 / 20.0);
            let above = city.standing(at).height() - city.ground(at);
            let beside: Vec<_> = city
                .obstacles()
                .iter()
                .filter(|one| one.a.distance(at).min(one.b.distance(at)) < 1.5)
                .collect();
            assert!(city.can_stand(at, 0.3, above), "{at}: {beside:?}");
        }
    }
    // Into the basin one steps from the square without a jump; its floor
    // is five centimetres under the water, half a metre under the garden.
    let square = told(city, -258.0, -112.0);
    let wading = walked(city, square, Vec2::new(-1.0, 0.0), 8);
    let (feet, there) = (wading.feet(), wading.position());
    assert!(square.distance(there) > 10.0, "{there}");
    assert!((feet - 6.92).abs() < 0.03, "{feet} at {there}");
    // Right over the step of pink stone.
    let garden = city.ground(told(city, -282.0, -120.5));
    assert!((garden - feet - 0.5).abs() < 0.1, "{garden}");
    // Its walls stop: the scarp where it is at the height of the feet.
    for at in [
        (-296.5, -145.5),
        (-302.5, -124.0),
        (-312.0, -112.0),
        (-337.0, -95.0),
        (-325.0, -120.0),
    ] {
        assert!(!city.can_stand(Vec2::from(at), 0.3, 0.0), "{at:?}");
    }
}

/// Walks along a line of points of the plan, corner after corner, looking at
/// the next one every quarter of a second as anybody does, and says where it
/// stopped if it did not get to the last.
fn strolled(city: &City, line: &[(f32, f32)]) -> Result<(), String> {
    use rimini_domain::units::{Axis, TICK_RATE};
    use rimini_domain::walk::WalkInput;

    let ahead = WalkInput {
        forward: Axis::clamped(1.0),
        ..WalkInput::default()
    };
    let mut here = told(city, line[0].0, line[0].1);
    for &(x, y) in &line[1..] {
        let next = told(city, x, y);
        // Twice as long as it takes, for going round a pot.
        let glances = (here.distance(next) / 1.4 * 8.0).ceil() as u32 + 4;
        for _ in 0..glances {
            if here.distance(next) < 0.3 {
                break;
            }
            let mut walker = walked(city, here, next - here, 0);
            for _ in 0..TICK_RATE / 4 {
                walker.step(city, &ahead);
            }
            here = walker.position();
        }
        if here.distance(next) > 0.5 {
            return Err(format!("stopped at {here} going to {next}"));
        }
    }
    Ok(())
}

#[test]
fn via_marecchia_has_the_houses_of_its_two_photographs_one_by_one() {
    use rimini_domain::hung::Hung;
    use rimini_domain::seen::Side;

    let city = &rimini().city;
    // A step behind each front: the house, its colour, how high its gutter
    // is. From the west, first the side of the river, then the other.
    for (at, colour, eaves) in [
        ((-289.2, 385.2), [0xde, 0xac, 0x5c], 7.2),
        ((-284.6, 388.6), [0xea, 0xbf, 0x8d], 5.9),
        ((-287.8, 378.2), [0xe6, 0xba, 0x75], 6.05),
        ((-284.4, 380.4), [0xcc, 0xc2, 0xc6], 5.3),
        ((-281.1, 382.3), [0xea, 0xc2, 0xaa], 5.45),
        ((-190.6, 427.2), [0x7e, 0x9f, 0x87], 6.4),
        ((-186.2, 429.2), [0xdc, 0xba, 0xb0], 6.55),
        ((-182.6, 431.0), [0xc8, 0xbd, 0xaf], 6.6),
        ((-179.6, 433.2), [0xaa, 0xbf, 0xd2], 6.7),
    ] {
        let house = city
            .building_at(told(city, at.0, at.1))
            .unwrap_or_else(|| panic!("no house at {at:?}"));
        let seen = house.seen().map(|(_, seen)| seen);
        assert!(seen.is_some_and(|seen| !seen.on(Side::Front).is_empty()));
        assert_eq!(house.wall_colour(), Colour(colour), "{at:?}");
        assert!(
            (house.eaves() - house.base() - eaves).abs() < 0.01,
            "{at:?}"
        );
    }
    // The green one is faced with tiles, laid like bricks.
    let green = city.building_at(told(city, -190.6, 427.2)).expect("green");
    assert_eq!(green.finish(), WallFinish::Brick);
    // The yellow house has its two boxes of flowers and a pipe.
    let yellow = city.building_at(told(city, -287.8, 378.2)).expect("yellow");
    let (_, seen) = yellow.seen().expect("its walls");
    let hung: Vec<&Hung> = seen.hung(Side::Front).collect();
    let flowers = |thing: &&&Hung| matches!(thing, Hung::Flowers(_));
    assert_eq!(hung.iter().filter(flowers).count(), 2);
    assert!(hung.iter().any(|thing| matches!(thing, Hung::Pipe(_))));
}

#[test]
fn the_borgo_stands_on_its_cadastre_and_one_walks_through_its_lanes() {
    use rimini_domain::city::{Paving, Street};
    use rimini_domain::light::{Known, LightKind};

    let import = rimini();
    let city = &import.city;
    assert_eq!(import.report.houses.1, 0, "{}", import.report);
    // A lot for each parcel of the cadastre between the river and via Trai.
    let (low, high) = (told(city, -400.0, 345.0), told(city, -120.0, 560.0));
    let borgo = Aabb {
        min: low.min(high),
        max: low.max(high),
    };
    let houses = city
        .buildings_in(borgo)
        .iter()
        .filter(|house| house.lot().is_some())
        .count();
    assert!(houses > 240, "{houses}");
    // Where the photograph was taken from the lane is four metres from wall
    // to wall in the cadastre: the map alone has it a metre narrower.
    let eye = Vec2::new(-295.5, 377.36);
    let across = Vec2::new(-0.53, 0.848);
    let wall = |way: f32| {
        (0..60)
            .map(|step| step as f32 * 0.05)
            .find(|out| {
                let at = eye + across * (way * out);
                city.building_at(told(city, at.x, at.y)).is_some()
            })
            .expect("a wall")
    };
    let wide = wall(1.0) + wall(-1.0);
    assert!((3.8..4.3).contains(&wide), "{wide}");
    // All its lanes are laid herringbone, the photographed one 2.8 m wide.
    let laid: Vec<&Street> = city
        .streets()
        .iter()
        .filter(|street| street.paving() == Paving::Chevron)
        .collect();
    assert_eq!(laid.len(), 21);
    let measured = |street: &&&Street| (street.width() - 2.8).abs() < 1e-3;
    assert!(laid.iter().filter(measured).count() >= 1);
    // One walks along them, by the pots and under the lanterns.
    for lane in [
        &[
            (-311.5, 367.5),
            (-294.1, 378.6),
            (-276.9, 390.1),
            (-266.4, 396.7),
            (-253.3, 407.3),
            (-242.6, 413.5),
            (-227.6, 418.3),
            (-205.5, 426.2),
            (-188.6, 432.6),
            (-175.9, 441.5),
            (-160.8, 456.1),
        ][..],
        &[
            (-306.8, 412.4),
            (-296.0, 426.3),
            (-278.9, 437.6),
            (-255.3, 454.1),
            (-236.3, 465.1),
        ],
        &[
            (-370.9, 401.8),
            (-344.4, 428.9),
            (-325.0, 449.1),
            (-308.4, 463.0),
            (-289.9, 477.8),
        ],
        &[
            (-205.5, 426.2),
            (-211.2, 438.0),
            (-222.0, 454.5),
            (-243.4, 491.3),
        ],
    ] {
        assert_eq!(strolled(city, lane), Ok(()));
    }
    // What hangs over them.
    assert_eq!(city.cables().len(), 4);
    let lanterns = city.lights().iter().filter(|light| {
        matches!(light.kind(), LightKind::Wall { arm: Some(_), .. })
            && light.known() == Known::Seen
            && borgo.contains(light.at())
    });
    assert_eq!(lanterns.count(), 3);
}

#[test]
fn between_the_borgo_and_the_water_are_closed_gardens_and_not_a_promenade() {
    let city = &rimini().city;
    // Behind the row of via Marecchia: grass, up to the wall on the water.
    for (x, y) in [(-254.0, 379.0), (-262.0, 373.0), (-215.0, 398.0)] {
        let at = told(city, x, y);
        assert!(city.building_at(at).is_none(), "{x} {y}");
        let green = city
            .areas()
            .iter()
            .any(|area| area.kind() == AreaKind::Green && area.outline().contains(at));
        assert!(green, "{x} {y}");
    }
    // From the little square and along the wall on the water nobody gets in.
    for (from, to) in [
        ((-233.0, 398.0), (-246.0, 384.0)),
        ((-305.0, 347.9), (-296.0, 353.5)),
    ] {
        let (from, to) = (told(city, from.0, from.1), told(city, to.0, to.1));
        let walker = walked(city, from, to - from, 12);
        assert!(
            walker.position().distance(to) > 1.0,
            "{}",
            walker.position()
        );
    }
}

#[test]
fn san_giuliano_has_the_bodies_the_laser_saw_and_its_tower() {
    let city = &rimini().city;
    // The nave, its choir, the lower body along it: eaves over the ground.
    for ((x, y), eaves) in [
        ((-387.8, 497.7), 12.4),
        ((-400.4, 507.5), 11.6),
        ((-396.5, 492.0), 9.2),
    ] {
        let body = city
            .building_at(told(city, x, y))
            .unwrap_or_else(|| panic!("nothing at {x}, {y}"));
        let high = body.eaves() - body.base();
        assert!((high - eaves).abs() < 0.35, "{x} {y}: {high}");
    }
    let tower = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::ClockTower(tower)
                if tower.centre().distance(told(city, -385.5, 486.4)) < 1.0 =>
            {
                Some(tower)
            }
            _ => None,
        })
        .expect("the bell tower");
    assert!((tower.levels()[3] - 23.4).abs() < 0.1);
}

#[test]
fn porta_galliana_stands_in_its_hollow_and_one_goes_through_it() {
    let import = rimini();
    let city = &import.city;
    assert!(
        !import
            .report
            .left_out
            .contains_key("muro antico con misure che non stanno insieme")
    );
    // A place told from the gate: along its wall, out of its front.
    let gate = |u: f32, v: f32| {
        let foot = (-46.23, 438.585);
        told(
            city,
            foot.0 - 0.7642 * u + 0.6449 * v,
            foot.1 + 0.6449 * u + 0.7642 * v,
        )
    };
    // And from the wall on the port: along it, away from it.
    let port = |x: f32, d: f32| {
        told(
            city,
            -45.807 + 0.6947 * x + 0.7193 * d,
            444.901 + 0.7193 * x - 0.6947 * d,
        )
    };
    let walls: Vec<_> = city
        .monuments()
        .iter()
        .filter_map(|monument| match monument {
            Monument::OldWall(wall) => Some(wall),
            _ => None,
        })
        .collect();
    assert_eq!(walls.len(), 11);
    let arch = walls
        .iter()
        .find(|wall| !wall.openings().is_empty())
        .expect("the wall with the arch");
    // Eleven metres long, its front to the north-east, its twelve stones.
    let ((left, right), _) = arch.extent();
    assert!((right - left - 11.0).abs() < 1.6, "{left} {right}");
    assert!(arch.towards().distance(Vec2::new(0.645, 0.764)) < 0.01);
    assert!(arch.stones().len() >= 12);
    // The hollow is three metres under the street.
    let (floor, street) = (
        city.ground(gate(-1.5, -4.5)),
        city.ground(gate(-10.5, -4.5)),
    );
    assert!((floor - 0.55).abs() < 0.05, "{floor}");
    assert!((3.4..4.0).contains(&street), "{street}");
    // From the pebbles under the arch, over the footbridge, onto the gravel.
    let (from, to) = (gate(-1.45, -5.5), gate(-1.55, 11.5));
    let through = walked(city, from, to - from, 16);
    assert!(
        through.position().distance(from) > 16.0,
        "stopped at {}",
        through.position()
    );
    // Down the steps of corten to the pebbles.
    let (from, to) = (port(-32.2, -1.7), port(-14.0, -0.3));
    let down = walked(city, from, to - from, 14);
    assert!(down.position().distance(to) < 3.5, "{}", down.position());
    assert!(down.feet() < 0.9, "{}", down.feet());
    // Up the path of the garden.
    let (from, to) = (port(9.0, 6.6), port(35.5, 6.2));
    let up = walked(city, from, to - from, 24);
    assert!(up.position().distance(from) > 24.0, "{}", up.position());
    assert!(up.feet() > 2.1, "{}", up.feet());
    // Beside the arch there is a wall.
    let (from, to) = (gate(-4.5, 2.6), gate(-4.5, -2.0));
    let against = walked(city, from, to - from, 5);
    assert!(against.position().distance(to) > 1.8);
}

#[test]
fn one_comes_to_every_bridge_in_one_gentle_slope() {
    let city = &rimini().city;
    // The head of each, the way away from it, and how far aside of its axis
    // the carriageway, the cycle paths and the pavements lie.
    let heads = [
        (
            "the Mille, from the town",
            (-12.7, 490.3),
            (0.787, -0.617),
            7.0,
        ),
        (
            "the Mille, from the Borgo",
            (-46.2, 516.5),
            (-0.787, 0.617),
            7.0,
        ),
        (
            "the Resistenza, from the west",
            (161.4, 771.7),
            (-0.8, 0.6),
            5.0,
        ),
        (
            "the Resistenza, from the east",
            (196.2, 746.0),
            (0.8, -0.6),
            5.0,
        ),
        (
            "Tiberio, from the Borgo",
            (-322.1, 344.6),
            (-0.513, 0.858),
            3.0,
        ),
        (
            "Tiberio, from the town",
            (-287.0, 285.8),
            (0.513, -0.858),
            3.0,
        ),
    ];
    for (name, (east, north), (x, y), wide) in heads {
        let (head, out) = (told(city, east, north), Vec2::new(x, y));
        for aside in [-wide, -wide * 0.5, 0.0, wide * 0.5, wide] {
            let heights: Vec<f32> = (1..=22_u8)
                .map(|step| head + out * f32::from(step) + out.perp() * aside)
                .map(|at| city.ground(at))
                .collect();
            let (first, last) = (heights[0], heights[21]);
            // No hollow and no hump between the bridge and the street.
            let (low, high) = (first.min(last) - 0.12, first.max(last) + 0.12);
            assert!(
                heights.iter().all(|height| (low..high).contains(height)),
                "{name}, {aside} m aside: {heights:?}"
            );
            let steepest = heights
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).abs())
                .fold(0.0, f32::max);
            assert!(steepest < 0.09, "{name}, {aside} m aside: {heights:?}");
        }
    }
    // Before the Mille as the survey of 2023-24 has it, on the carriageway:
    // from 3,75 m at the head to 3,35 twenty metres on.
    for (away, seen) in [(3.0, 3.75), (10.0, 3.75), (20.0, 3.35)] {
        let found = city.ground(told(city, -12.7 + 0.787 * away, 490.3 - 0.617 * away));
        assert!((found - seen).abs() < 0.15, "{away} m on: {found}");
    }
}

#[test]
fn no_tree_stands_against_the_foot_of_a_wall_that_hides_under_its_crown() {
    use rimini_domain::city::PropKind;
    use rimini_domain::math::sin_cos;
    use rimini_domain::quay::Laid;

    let city = &rimini().city;
    let trees = || {
        city.props()
            .iter()
            .filter(|prop| matches!(prop.kind, PropKind::Tree(_)))
    };
    let mut low = 0;
    for tree in trees() {
        // On the paving of a low quay: in the grass at the foot of the old
        // walls trees do grow.
        let mut quays = city.terrain().quays().iter();
        let facet = quays.find_map(|quay| quay.facets().iter().find(|facet| facet.holds(tree.at)));
        if !facet.is_some_and(|facet| matches!(facet.laid(), Laid::Paved(..))) {
            continue;
        }
        low += 1;
        for way in 0..16_u8 {
            let (sin, cos) = sin_cos(f32::from(way) * std::f32::consts::TAU / 16.0);
            let up = |step: u8| {
                let along = |away: f32| city.ground(tree.at + Vec2::new(cos, sin) * away);
                let away = f32::from(step) * 0.25;
                along(away) - along(away - 0.25)
            };
            assert!((1..=8).all(|step| up(step) < 0.8), "a tree at {}", tree.at);
        }
    }
    assert!(low < 40, "{low} trees on the quays");
    // The three pines behind the court of piazza sull'Acqua look over its
    // wall from the ground above.
    for (east, north) in [(-395.6, 366.6), (-389.6, 365.6), (-382.7, 365.6)] {
        let at = told(city, east, north);
        let pine = trees()
            .find(|tree| tree.at.distance(at) < 1.5)
            .expect("a pine");
        assert!(city.ground(pine.at) > 2.0, "{}", city.ground(pine.at));
    }
}

/// The Corso between piazza Tre Martiri and the Arch: where its front steps
/// out by two metres the portico goes with it, and one comes in from the
/// street between any two piers.
#[test]
fn the_porticoes_of_the_corso_have_no_wall_before_them() {
    let city = &rimini().city;
    // Along the way the map draws under them, from its beginning to its end.
    let (from, to) = (told(city, 143.8, -249.2), told(city, 170.9, -283.1));
    let along = (to - from).normalize();
    let street = Vec2::new(along.y, -along.x);
    let mut under = 0;
    for step in 2..42_u8 {
        let at = from + along * f32::from(step);
        for out in [0.0, 1.0, 2.0, 3.0] {
            let place = at + street * out;
            // Under the floors above, or already out in the street.
            if let Some(over) = city.building_at(place) {
                assert!(over.base() > 3.0, "{place}: a closed house in the portico");
                under += 1;
            }
        }
    }
    assert!(under > 100, "{under}");
}

#[test]
fn the_bell_tower_of_san_gaudenzo_stands_beside_the_nave_with_its_clock_over_the_roof() {
    let import = rimini();
    let city = &import.city;
    // Where the picture from the air and the photograph through the gate
    // agree: against the north-west side of the nave. The map draws it five
    // metres away, inside it.
    let here = told(city, -282.5, -447.3);
    let tower = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::ClockTower(tower) if tower.centre().distance(here) < 0.5 => Some(tower),
            _ => None,
        })
        .expect("the bell tower");
    assert!((tower.side() - 3.73).abs() < 0.05, "{}", tower.side());
    let look = tower.look().expect("as somebody saw it");
    let (dial, _) = look.dial.expect("a clock");
    let nave = city
        .building_at(told(city, -279.0, -455.0))
        .expect("the nave");
    let ridge = nave.eaves() + 2.7;
    assert!((nave.eaves() - 13.55).abs() < 0.05, "{}", nave.eaves());
    // From the gate one sees the clock past the front, over the low wall.
    assert!(dial > nave.eaves() && dial > ridge - 0.5, "{dial}");
    assert!((tower.levels()[3] - 25.4).abs() < 0.05);
}

#[test]
fn the_walls_beside_porta_montanara_hold_up_the_ground_behind_them() {
    let import = rimini();
    let city = &import.city;
    let ground = |x: f32, y: f32| city.ground(told(city, x, y));
    // Fifty, a hundred metres north-west of the gate: the lane at the foot,
    // the path over it (heights by the laser of the Region).
    for (foot, over, low, high) in [
        ((-244.8, -347.9), (-239.3, -344.5), 5.65, 8.5),
        ((-272.1, -305.9), (-266.5, -302.5), 5.45, 9.55),
    ] {
        let (foot, over) = (ground(foot.0, foot.1), ground(over.0, over.1));
        assert!((foot - low).abs() < 0.25, "at the foot {foot}");
        assert!((over - high).abs() < 0.25, "over it {over}");
    }
    // Between them a wall, and on it a parapet of old bricks one looks over.
    let falls = city.falls().iter().filter(|fall| {
        fall.from.distance(told(city, -269.1, -304.1)) < 4.0 && fall.high.0 - fall.low.0 > 3.5
    });
    assert!(falls.count() > 0);
    let parapets = city.barriers().iter().filter(|barrier| {
        let make = barrier.make();
        make.is_some_and(|make| make.masonry() == Masonry::OldBrick && make.worn() > 0.0)
    });
    let long: f32 = parapets.map(|barrier| barrier.line().length()).sum();
    assert!(long > 250.0, "{long}");
}

#[test]
fn the_roman_street_under_porta_montanara_is_nine_stones_one_walks_on() {
    let import = rimini();
    let city = &import.city;
    let gate = city
        .monuments()
        .iter()
        .find_map(|monument| match monument {
            Monument::Arch(arch) if arch.name() == Some("Porta Montanara") => Some(arch),
            _ => None,
        })
        .expect("the gate");
    let slabs = gate.blocks().expect("block by block").slabs();
    assert_eq!(slabs.len(), 9);
    for slab in slabs {
        let at = Blockwork::place(gate, slab.middle());
        let over = city.standing(at).height() - city.ground(at);
        assert!((over - slab.height).abs() < 1e-3, "{at}: {over}");
        assert!(city.is_free(at, BODY_RADIUS), "{at}");
    }
}

#[test]
fn the_temple_stands_unfinished_behind_its_sunken_court() {
    use rimini_domain::basilica::{SIDE_DOOR, SIDE_STEPS, STEPS};
    let import = rimini();
    let city = &import.city;
    let mut wrapped = city.buildings().iter().filter_map(Building::basilica);
    let church = wrapped.next().expect("the church wrapped in marble");
    assert!(wrapped.next().is_none());
    let measures = church.measures();
    // The front is 30 metres wide, looks at north-west, and its two high
    // pilasters were never finished: the right one goes higher.
    assert!((measures.shell.half * 2.0 - 30.34).abs() < 0.1);
    assert!(measures.towards.x < -0.5 && measures.towards.y > 0.7);
    let stumps = measures.unfinished.stumps;
    assert!(stumps.1 - stumps.0 > 2.0 && stumps.1 > measures.heights.roof.1);
    // Seven arches on each side, and the bell tower behind on the left.
    assert_eq!(church.openings().count(), 7);
    // It stands where the national laser saw it, not where the map has it.
    let bell = church.at(measures.bell.at);
    assert!(bell.distance(Vec2::new(229.4, -133.1)) < 1.5, "{bell}");

    // The court before it lies lower than the street, two steps down on its
    // front, with the lane to the doorway in its middle.
    let ground = |at: (f32, f32)| city.ground(church.at(at));
    let (court, street) = (ground((-8.0, 8.0)), ground((-8.0, 16.5)));
    assert!((0.15..0.45).contains(&(street - court)), "{court} {street}");
    // Twenty-six thick bollards around it, with a wide gap at the lane.
    let near = |prop: &&rimini_domain::city::Prop| {
        matches!(prop.kind, PropKind::Bollard(_)) && prop.at.distance(church.at((0.0, 7.0))) < 18.0
    };
    assert_eq!(city.props().iter().filter(near).count(), 26);

    // One comes from the street to the leaves of the doorway, over the step
    // and onto the sill.
    let (from, sill) = (church.at((0.0, 17.5)), church.at((0.0, -1.1)));
    let walker = walked(city, from, sill - from, 8);
    let over = walker.feet() - city.ground(church.at((0.0, 2.0)));
    let short = walker.position().distance(sill);
    assert!(over > STEPS.0 + 0.03 && over < STEPS.1 + 0.03, "{over}");
    assert!(short < 0.3, "{short}");
    let on_it = city.standing(sill).height() - city.ground(church.at((0.0, 2.0)));
    assert!((on_it - STEPS.1).abs() < 0.03, "{on_it}");
    // And from the street behind up the round steps of the side door.
    let door = (measures.old.half, -measures.shell.deep - SIDE_DOOR);
    let landing = city.standing(church.at((door.0 + 0.8, door.1))).height();
    let front = city
        .standing(church.at((door.0 + 0.8, door.1 - 3.0)))
        .height();
    assert!(
        (landing - front - (SIDE_STEPS[4].1 - SIDE_STEPS[0].1)).abs() < 0.15 || front < landing
    );
}

#[test]
fn the_round_palace_of_viale_tiberio_goes_round_with_its_seven_axes() {
    use rimini_domain::seen::Side;

    let city = &rimini().city;
    let palace = city
        .building_at(told(city, -384.9, 435.5))
        .expect("the palace");
    let (_, seen) = palace.seen().expect("looked at");
    let line = seen.front_line().expect("it goes round");
    assert!((line.length() - 32.3).abs() < 1.0, "{}", line.length());
    // From the avenue round to the lane it turns by about eighty degrees...
    let (start, end) = (line.at(1.0, 1.0).faces, line.at(27.0, 27.0).faces);
    assert!(start.dot(end) < 0.45, "{start} {end}");
    // ...and has two rows of seven windows, shops and a door under them.
    let front = seen.on(Side::Front);
    let over = front.iter().filter(|opening| opening.heights.0 > 4.0);
    assert_eq!(over.count(), 14);
    assert_eq!(front.len(), 21);
    // One walks along it all the way, a step away from the wall.
    let mut metre = 1.0;
    while metre < 28.0 {
        let spot = line.at(metre, metre);
        let beside = spot.foot + spot.out * 0.9;
        assert!(city.is_free(beside, BODY_RADIUS), "at {metre}");
        metre += 1.5;
    }
}
